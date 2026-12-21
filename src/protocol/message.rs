//! The messages peers exchange, the signed envelope around them and the log
//! entries they are recorded in.
//!
//! Every message travels as a [`SignedMessage`]: the sender's player ID, the
//! body and an Ed25519 signature over both. The sender's ID in the envelope
//! is the "player ID" field of each message in the protocol's table. Every
//! body carries the game ID, so a message can never be replayed into another
//! game; moves, rolls and reveals also carry their turn or roll index.

use std::fmt;

use super::codec::{Canonical, DecodeError, DecodeResult, Decoder, Encoder};
use super::crypto::{sha256, verify, KeyPair, Signature};
use super::genesis::GenesisRecord;
use super::{Hash, PlayerId, RollIndex, Turn};

const MESSAGE_SIG_DOMAIN: &[u8] = b"p2p-turn/message/v1";

/// Join or rejoin a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hello {
    pub game_id: Hash,
    pub rules_version: u32,
    pub last_turn: Turn,
    pub state_hash: Hash,
}

/// Play a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub game_id: Hash,
    pub turn: Turn,
    pub prev_state_hash: Hash,
    pub move_data: Vec<u8>,
    pub roll_indexes: Vec<RollIndex>,
}

/// Confirms a turn's entry was applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ack {
    pub game_id: Hash,
    pub turn: Turn,
    /// Hash of the signed MOVE (or ruling) received.
    pub entry_hash: Hash,
    pub state_hash: Hash,
}

/// Starts a dice roll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollRequest {
    pub game_id: Hash,
    pub turn: Turn,
    pub roll_index: RollIndex,
    /// Ascending player IDs.
    pub participants: Vec<PlayerId>,
}

/// Adds one player's link to a roll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiceReveal {
    pub game_id: Hash,
    pub turn: Turn,
    pub roll_index: RollIndex,
    pub link: Hash,
}

/// Commits to a fresh hash chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewAnchor {
    pub game_id: Hash,
    pub anchor: Hash,
    pub first_roll_index: RollIndex,
}

/// Shows the peer is alive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heartbeat {
    pub game_id: Hash,
    pub last_turn: Turn,
}

/// Asks for missed log entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncRequest {
    pub game_id: Hash,
    pub first_turn: Turn,
}

/// The signed log entries since a turn, and the messages of the turn in
/// progress.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncResponse {
    pub game_id: Hash,
    pub entries: Vec<LogEntry>,
    pub pending: Vec<SignedMessage>,
}

/// Reports cheating with proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheatReport {
    pub game_id: Hash,
    pub accused: PlayerId,
    pub proof: CheatProof,
}

/// What to do about a long absence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoteChoice {
    KeepWaiting,
    SkipTurns,
    Bot,
}

/// One player's vote on a long absence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vote {
    pub game_id: Hash,
    /// The turn the vote was cast at, so it cannot be reused after the
    /// absent player's status changes.
    pub turn: Turn,
    pub absent: PlayerId,
    pub choice: VoteChoice,
}

/// The message a turn's entry is waiting for, when it times out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owed {
    Move,
    Ack,
}

/// A log entry not proposed by the active player's own MOVE: what the
/// protocol does about a timeout, a cheat, a vote, a bot's turn or a return.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ruling {
    /// `player` let a timeout pass while owing a message.
    Timeout { player: PlayerId, owed: Owed },
    /// `accused` cheated; the proof forfeits it.
    Cheat {
        accused: PlayerId,
        proof: CheatProof,
    },
    /// A majority of all players decided on `absent`.
    Vote {
        absent: PlayerId,
        choice: VoteChoice,
        votes: Vec<SignedMessage>,
    },
    /// The bot plays `player`'s turn, with the rolls the ruling lists.
    BotTurn { player: PlayerId },
    /// `player`, skipped or played by a bot, is back.
    Return { player: PlayerId },
}

/// A ruling proposed for a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RulingMsg {
    pub game_id: Hash,
    pub turn: Turn,
    pub prev_state_hash: Hash,
    pub ruling: Ruling,
    pub roll_indexes: Vec<RollIndex>,
}

/// The signed messages that prove a player cheated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheatProof {
    /// Two different signed messages for the same turn or roll.
    Equivocation {
        a: Box<SignedMessage>,
        b: Box<SignedMessage>,
    },
    /// A MOVE by a player who was not the active player at that turn.
    OutOfTurn { mv: Box<SignedMessage> },
    /// A MOVE the rules refuse, with the ROLL and reveals of its dice.
    IllegalMove {
        mv: Box<SignedMessage>,
        rolls: Vec<SignedMessage>,
    },
    /// A MOVE that leaves out a roll its sender made that turn.
    OmittedRoll {
        mv: Box<SignedMessage>,
        roll: Box<SignedMessage>,
    },
    /// A dice link that does not hash to the player's anchor. `anchor` is
    /// the NEW_ANCHOR of the chain, or none for the genesis chain.
    BadLink {
        reveal: Box<SignedMessage>,
        anchor: Option<Box<SignedMessage>>,
    },
    /// A ROLL with fewer than two participants, an unknown or repeated
    /// player, or without its sender.
    BadRoll { roll: Box<SignedMessage> },
    /// A ROLL listing the accused, which never revealed before the timeout.
    WithheldReveal { roll: Box<SignedMessage> },
}

/// Every message of the protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Hello(Hello),
    Move(Move),
    Ack(Ack),
    Roll(RollRequest),
    DiceReveal(DiceReveal),
    NewAnchor(NewAnchor),
    Heartbeat(Heartbeat),
    SyncRequest(SyncRequest),
    SyncResponse(SyncResponse),
    CheatReport(CheatReport),
    Vote(Vote),
    Ruling(RulingMsg),
}

impl Body {
    pub fn game_id(&self) -> &Hash {
        match self {
            Self::Hello(m) => &m.game_id,
            Self::Move(m) => &m.game_id,
            Self::Ack(m) => &m.game_id,
            Self::Roll(m) => &m.game_id,
            Self::DiceReveal(m) => &m.game_id,
            Self::NewAnchor(m) => &m.game_id,
            Self::Heartbeat(m) => &m.game_id,
            Self::SyncRequest(m) => &m.game_id,
            Self::SyncResponse(m) => &m.game_id,
            Self::CheatReport(m) => &m.game_id,
            Self::Vote(m) => &m.game_id,
            Self::Ruling(m) => &m.game_id,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Hello(_) => "HELLO",
            Self::Move(_) => "MOVE",
            Self::Ack(_) => "ACK",
            Self::Roll(_) => "ROLL",
            Self::DiceReveal(_) => "DICE_REVEAL",
            Self::NewAnchor(_) => "NEW_ANCHOR",
            Self::Heartbeat(_) => "HEARTBEAT",
            Self::SyncRequest(_) => "SYNC_REQUEST",
            Self::SyncResponse(_) => "SYNC_RESPONSE",
            Self::CheatReport(_) => "CHEAT_REPORT",
            Self::Vote(_) => "VOTE",
            Self::Ruling(_) => "RULING",
        }
    }
}

/// What a player may say only once: a second, different message with the
/// same slot from the same sender is equivocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Slot {
    Move(Turn),
    Roll(RollIndex),
    Reveal(RollIndex),
    Anchor(RollIndex),
}

/// A message, its sender and the sender's signature over both.
#[derive(Clone, PartialEq, Eq)]
pub struct SignedMessage {
    pub from: PlayerId,
    pub body: Body,
    pub signature: Signature,
}

impl fmt::Debug for SignedMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} from {}: {:?}",
            self.body.name(),
            self.from,
            self.body
        )
    }
}

fn signing_bytes(from: PlayerId, body: &Body) -> Vec<u8> {
    let mut e = Encoder::new();
    e.fixed(MESSAGE_SIG_DOMAIN).u32(from);
    body.encode(&mut e);
    e.finish()
}

impl SignedMessage {
    pub fn sign(from: PlayerId, key: &KeyPair, body: Body) -> Self {
        let signature = key.sign(&signing_bytes(from, &body));
        Self {
            from,
            body,
            signature,
        }
    }

    /// Checks the signature against the sender's key in the genesis record.
    pub fn verify(&self, genesis: &GenesisRecord) -> bool {
        genesis.player(self.from).is_some_and(|p| {
            verify(
                &p.public_key,
                &signing_bytes(self.from, &self.body),
                &self.signature,
            )
        })
    }

    /// SHA-256 of the whole signed message: what an ACK confirms.
    pub fn hash(&self) -> Hash {
        sha256(&[&self.to_bytes()])
    }

    pub fn slot(&self) -> Option<Slot> {
        match &self.body {
            Body::Move(m) => Some(Slot::Move(m.turn)),
            Body::Roll(m) => Some(Slot::Roll(m.roll_index)),
            Body::DiceReveal(m) => Some(Slot::Reveal(m.roll_index)),
            Body::NewAnchor(m) => Some(Slot::Anchor(m.first_roll_index)),
            _ => None,
        }
    }

    /// The turn a MOVE or ruling proposes an entry for.
    pub fn proposal_turn(&self) -> Option<Turn> {
        match &self.body {
            Body::Move(m) => Some(m.turn),
            Body::Ruling(r) => Some(r.turn),
            _ => None,
        }
    }

    pub fn proposal_prev_hash(&self) -> Option<&Hash> {
        match &self.body {
            Body::Move(m) => Some(&m.prev_state_hash),
            Body::Ruling(r) => Some(&r.prev_state_hash),
            _ => None,
        }
    }

    pub fn proposal_rolls(&self) -> &[RollIndex] {
        match &self.body {
            Body::Move(m) => &m.roll_indexes,
            Body::Ruling(r) => &r.roll_indexes,
            _ => &[],
        }
    }

    pub fn as_roll(&self) -> Option<&RollRequest> {
        match &self.body {
            Body::Roll(r) => Some(r),
            _ => None,
        }
    }

    pub fn as_reveal(&self) -> Option<&DiceReveal> {
        match &self.body {
            Body::DiceReveal(r) => Some(r),
            _ => None,
        }
    }

    pub fn as_move(&self) -> Option<&Move> {
        match &self.body {
            Body::Move(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_ack(&self) -> Option<&Ack> {
        match &self.body {
            Body::Ack(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_anchor(&self) -> Option<&NewAnchor> {
        match &self.body {
            Body::NewAnchor(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_vote(&self) -> Option<&Vote> {
        match &self.body {
            Body::Vote(v) => Some(v),
            _ => None,
        }
    }
}

/// One turn of the signed log: the entry that decided it, the dice and
/// anchors that went with it, the ACKs it collected and the state hash after
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub turn: Turn,
    /// The signed MOVE or ruling.
    pub proposal: SignedMessage,
    /// Every ROLL of the turn, each followed by its DICE_REVEALs.
    pub rolls: Vec<SignedMessage>,
    /// NEW_ANCHOR messages received during the turn.
    pub anchors: Vec<SignedMessage>,
    pub acks: Vec<SignedMessage>,
    pub state_hash: Hash,
}

impl LogEntry {
    pub fn entry_hash(&self) -> Hash {
        self.proposal.hash()
    }
}

// --- Canonical encodings -------------------------------------------------

fn enc_msgs(e: &mut Encoder, msgs: &[SignedMessage]) {
    e.list(msgs, |e, m| m.encode(e));
}

fn dec_msgs(d: &mut Decoder) -> DecodeResult<Vec<SignedMessage>> {
    d.list(SignedMessage::decode)
}

fn enc_u32s(e: &mut Encoder, v: &[u32]) {
    e.list(v, |e, x| {
        e.u32(*x);
    });
}

fn enc_u64s(e: &mut Encoder, v: &[u64]) {
    e.list(v, |e, x| {
        e.u64(*x);
    });
}

impl Canonical for SignedMessage {
    fn encode(&self, e: &mut Encoder) {
        e.u32(self.from);
        self.body.encode(e);
        e.fixed(&self.signature);
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        d.nested(|d| {
            Ok(Self {
                from: d.u32()?,
                body: Body::decode(d)?,
                signature: d.array()?,
            })
        })
    }
}

impl Canonical for LogEntry {
    fn encode(&self, e: &mut Encoder) {
        e.u64(self.turn);
        self.proposal.encode(e);
        enc_msgs(e, &self.rolls);
        enc_msgs(e, &self.anchors);
        enc_msgs(e, &self.acks);
        e.hash(&self.state_hash);
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        Ok(Self {
            turn: d.u64()?,
            proposal: SignedMessage::decode(d)?,
            rolls: dec_msgs(d)?,
            anchors: dec_msgs(d)?,
            acks: dec_msgs(d)?,
            state_hash: d.hash()?,
        })
    }
}

impl VoteChoice {
    fn tag(self) -> u8 {
        match self {
            Self::KeepWaiting => 0,
            Self::SkipTurns => 1,
            Self::Bot => 2,
        }
    }

    fn from_tag(t: u8) -> DecodeResult<Self> {
        match t {
            0 => Ok(Self::KeepWaiting),
            1 => Ok(Self::SkipTurns),
            2 => Ok(Self::Bot),
            _ => Err(DecodeError("unknown vote choice")),
        }
    }
}

impl Canonical for CheatProof {
    fn encode(&self, e: &mut Encoder) {
        match self {
            Self::Equivocation { a, b } => {
                e.u8(1);
                a.encode(e);
                b.encode(e);
            }
            Self::OutOfTurn { mv } => {
                e.u8(2);
                mv.encode(e);
            }
            Self::IllegalMove { mv, rolls } => {
                e.u8(3);
                mv.encode(e);
                enc_msgs(e, rolls);
            }
            Self::OmittedRoll { mv, roll } => {
                e.u8(4);
                mv.encode(e);
                roll.encode(e);
            }
            Self::BadLink { reveal, anchor } => {
                e.u8(5);
                reveal.encode(e);
                match anchor {
                    None => {
                        e.u8(0);
                    }
                    Some(a) => {
                        e.u8(1);
                        a.encode(e);
                    }
                }
            }
            Self::BadRoll { roll } => {
                e.u8(6);
                roll.encode(e);
            }
            Self::WithheldReveal { roll } => {
                e.u8(7);
                roll.encode(e);
            }
        }
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        let boxed = |d: &mut Decoder| SignedMessage::decode(d).map(Box::new);
        Ok(match d.u8()? {
            1 => Self::Equivocation {
                a: boxed(d)?,
                b: boxed(d)?,
            },
            2 => Self::OutOfTurn { mv: boxed(d)? },
            3 => Self::IllegalMove {
                mv: boxed(d)?,
                rolls: dec_msgs(d)?,
            },
            4 => Self::OmittedRoll {
                mv: boxed(d)?,
                roll: boxed(d)?,
            },
            5 => Self::BadLink {
                reveal: boxed(d)?,
                anchor: match d.u8()? {
                    0 => None,
                    1 => Some(boxed(d)?),
                    _ => return Err(DecodeError("bad option tag")),
                },
            },
            6 => Self::BadRoll { roll: boxed(d)? },
            7 => Self::WithheldReveal { roll: boxed(d)? },
            _ => return Err(DecodeError("unknown cheat proof")),
        })
    }
}

impl Canonical for Ruling {
    fn encode(&self, e: &mut Encoder) {
        match self {
            Self::Timeout { player, owed } => {
                e.u8(1).u32(*player).u8(match owed {
                    Owed::Move => 0,
                    Owed::Ack => 1,
                });
            }
            Self::Cheat { accused, proof } => {
                e.u8(2).u32(*accused);
                proof.encode(e);
            }
            Self::Vote {
                absent,
                choice,
                votes,
            } => {
                e.u8(3).u32(*absent).u8(choice.tag());
                enc_msgs(e, votes);
            }
            Self::BotTurn { player } => {
                e.u8(4).u32(*player);
            }
            Self::Return { player } => {
                e.u8(5).u32(*player);
            }
        }
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        Ok(match d.u8()? {
            1 => Self::Timeout {
                player: d.u32()?,
                owed: match d.u8()? {
                    0 => Owed::Move,
                    1 => Owed::Ack,
                    _ => return Err(DecodeError("unknown owed message")),
                },
            },
            2 => Self::Cheat {
                accused: d.u32()?,
                proof: CheatProof::decode(d)?,
            },
            3 => Self::Vote {
                absent: d.u32()?,
                choice: VoteChoice::from_tag(d.u8()?)?,
                votes: dec_msgs(d)?,
            },
            4 => Self::BotTurn { player: d.u32()? },
            5 => Self::Return { player: d.u32()? },
            _ => return Err(DecodeError("unknown ruling")),
        })
    }
}

impl Canonical for Body {
    fn encode(&self, e: &mut Encoder) {
        match self {
            Self::Hello(m) => {
                e.u8(1)
                    .hash(&m.game_id)
                    .u32(m.rules_version)
                    .u64(m.last_turn)
                    .hash(&m.state_hash);
            }
            Self::Move(m) => {
                e.u8(2)
                    .hash(&m.game_id)
                    .u64(m.turn)
                    .hash(&m.prev_state_hash)
                    .bytes(&m.move_data);
                enc_u64s(e, &m.roll_indexes);
            }
            Self::Ack(m) => {
                e.u8(3)
                    .hash(&m.game_id)
                    .u64(m.turn)
                    .hash(&m.entry_hash)
                    .hash(&m.state_hash);
            }
            Self::Roll(m) => {
                e.u8(4).hash(&m.game_id).u64(m.turn).u64(m.roll_index);
                enc_u32s(e, &m.participants);
            }
            Self::DiceReveal(m) => {
                e.u8(5)
                    .hash(&m.game_id)
                    .u64(m.turn)
                    .u64(m.roll_index)
                    .hash(&m.link);
            }
            Self::NewAnchor(m) => {
                e.u8(6)
                    .hash(&m.game_id)
                    .hash(&m.anchor)
                    .u64(m.first_roll_index);
            }
            Self::Heartbeat(m) => {
                e.u8(7).hash(&m.game_id).u64(m.last_turn);
            }
            Self::SyncRequest(m) => {
                e.u8(8).hash(&m.game_id).u64(m.first_turn);
            }
            Self::SyncResponse(m) => {
                e.u8(9).hash(&m.game_id);
                e.list(&m.entries, |e, x| x.encode(e));
                enc_msgs(e, &m.pending);
            }
            Self::CheatReport(m) => {
                e.u8(10).hash(&m.game_id).u32(m.accused);
                m.proof.encode(e);
            }
            Self::Vote(m) => {
                e.u8(11)
                    .hash(&m.game_id)
                    .u64(m.turn)
                    .u32(m.absent)
                    .u8(m.choice.tag());
            }
            Self::Ruling(m) => {
                e.u8(12)
                    .hash(&m.game_id)
                    .u64(m.turn)
                    .hash(&m.prev_state_hash);
                m.ruling.encode(e);
                enc_u64s(e, &m.roll_indexes);
            }
        }
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        Ok(match d.u8()? {
            1 => Self::Hello(Hello {
                game_id: d.hash()?,
                rules_version: d.u32()?,
                last_turn: d.u64()?,
                state_hash: d.hash()?,
            }),
            2 => Self::Move(Move {
                game_id: d.hash()?,
                turn: d.u64()?,
                prev_state_hash: d.hash()?,
                move_data: d.bytes()?,
                roll_indexes: d.list(|d| d.u64())?,
            }),
            3 => Self::Ack(Ack {
                game_id: d.hash()?,
                turn: d.u64()?,
                entry_hash: d.hash()?,
                state_hash: d.hash()?,
            }),
            4 => Self::Roll(RollRequest {
                game_id: d.hash()?,
                turn: d.u64()?,
                roll_index: d.u64()?,
                participants: d.list(|d| d.u32())?,
            }),
            5 => Self::DiceReveal(DiceReveal {
                game_id: d.hash()?,
                turn: d.u64()?,
                roll_index: d.u64()?,
                link: d.hash()?,
            }),
            6 => Self::NewAnchor(NewAnchor {
                game_id: d.hash()?,
                anchor: d.hash()?,
                first_roll_index: d.u64()?,
            }),
            7 => Self::Heartbeat(Heartbeat {
                game_id: d.hash()?,
                last_turn: d.u64()?,
            }),
            8 => Self::SyncRequest(SyncRequest {
                game_id: d.hash()?,
                first_turn: d.u64()?,
            }),
            9 => Self::SyncResponse(SyncResponse {
                game_id: d.hash()?,
                entries: d.list(LogEntry::decode)?,
                pending: dec_msgs(d)?,
            }),
            10 => Self::CheatReport(CheatReport {
                game_id: d.hash()?,
                accused: d.u32()?,
                proof: CheatProof::decode(d)?,
            }),
            11 => Self::Vote(Vote {
                game_id: d.hash()?,
                turn: d.u64()?,
                absent: d.u32()?,
                choice: VoteChoice::from_tag(d.u8()?)?,
            }),
            12 => Self::Ruling(RulingMsg {
                game_id: d.hash()?,
                turn: d.u64()?,
                prev_state_hash: d.hash()?,
                ruling: Ruling::decode(d)?,
                roll_indexes: d.list(|d| d.u64())?,
            }),
            _ => return Err(DecodeError("unknown message type")),
        })
    }
}
