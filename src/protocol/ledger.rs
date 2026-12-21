//! The agreed history: the signed log, the state it produces, and the dice
//! bookkeeping (anchors, rolls, reveals) that goes with it.
//!
//! The same code checks a live turn, a log received from another peer and a
//! log loaded from disk, so a replay can never disagree with live play.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::dice::{combine_links, ChainBook, ChainError, Roll};
use super::genesis::{GenesisError, GenesisRecord};
use super::message::{Body, Owed, RollRequest, Ruling, SignedMessage};
use super::proof::roll_is_malformed;
use super::rules::GameRules;
use super::state::{transition, EntryKind, GameState, PlayerStatus, Rejection};
use super::{Hash, LogEntry, PlayerId, RollIndex, Turn, SNAPSHOT_EVERY};

/// A roll and how far it has got.
#[derive(Clone, Debug)]
pub struct RollRecord {
    pub msg: SignedMessage,
    pub req: RollRequest,
    /// Ordered by player ID, the order the links are combined in.
    pub reveals: BTreeMap<PlayerId, SignedMessage>,
    pub seed: Option<Hash>,
}

impl RollRecord {
    pub fn is_complete(&self) -> bool {
        self.seed.is_some()
    }

    pub fn missing(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.req
            .participants
            .iter()
            .copied()
            .filter(|p| !self.reveals.contains_key(p))
    }
}

/// Why a ROLL was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RollRejection {
    NotARoll,
    WrongGame,
    /// Anyone can see it is wrong: a cheat proof.
    Malformed,
    /// Another ROLL already has this index.
    Conflict,
    WrongTurn,
    /// The index is past the next one: an earlier ROLL is missing.
    Future,
    /// The index was already used.
    Stale,
    NotRoller,
    ParticipantNotPlaying,
    TooManyRolls,
    PreviousIncomplete,
}

/// Why a DICE_REVEAL was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevealRejection {
    NotAReveal,
    UnknownRoll,
    WrongTurn,
    NotParticipant,
    Conflict,
    Chain(ChainError),
}

/// Why a log does not check out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogError {
    Genesis(GenesisError),
    WrongTurn { expected: Turn, got: Turn },
    BadSignature(Turn),
    BadMessage(Turn, &'static str),
    Anchor(Turn, ChainError),
    Roll(Turn, RollRejection),
    Reveal(Turn, RevealRejection),
    Rejected(Turn, Rejection),
    StateHashMismatch(Turn),
    BadAck(Turn),
    NoQuorum(Turn),
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Genesis(e) => write!(f, "genesis record: {e}"),
            Self::WrongTurn { expected, got } => {
                write!(f, "entry for turn {got} where turn {expected} was expected")
            }
            Self::BadSignature(t) => write!(f, "turn {t}: a message has a bad signature"),
            Self::BadMessage(t, why) => write!(f, "turn {t}: {why}"),
            Self::Anchor(t, e) => write!(f, "turn {t}: new anchor: {e}"),
            Self::Roll(t, e) => write!(f, "turn {t}: roll: {e:?}"),
            Self::Reveal(t, e) => write!(f, "turn {t}: dice reveal: {e:?}"),
            Self::Rejected(t, e) => write!(f, "turn {t}: {e}"),
            Self::StateHashMismatch(t) => {
                write!(
                    f,
                    "turn {t}: the replayed state does not match the logged hash"
                )
            }
            Self::BadAck(t) => write!(f, "turn {t}: an ACK does not match the entry"),
            Self::NoQuorum(t) => write!(f, "turn {t}: not acknowledged by a majority"),
        }
    }
}

impl std::error::Error for LogError {}

/// A snapshot to start a load from: the state after `turn` and the rolls
/// carried into the next turn.
#[derive(Clone, Debug)]
pub struct Snapshot<S> {
    pub state: GameState<S>,
    pub carried: Vec<RollIndex>,
}

pub struct Ledger<R: GameRules> {
    genesis: GenesisRecord,
    game_id: Hash,
    state: GameState<R::State>,
    state_hash: Hash,
    /// `hashes[t]` is the state hash after turn `t`.
    hashes: Vec<Hash>,
    /// `entries[t - 1]` is turn `t`.
    entries: Vec<LogEntry>,
    snapshots: BTreeMap<Turn, Snapshot<R::State>>,
    chains: ChainBook,
    rolls: BTreeMap<RollIndex, RollRecord>,
    next_roll_index: RollIndex,
    /// Completed rolls the active player made but has not used yet, because
    /// a ruling took the turn they were made in.
    carried: Vec<RollIndex>,
    pending_anchors: Vec<SignedMessage>,
    anchor_msgs: BTreeMap<(PlayerId, RollIndex), SignedMessage>,
}

impl<R: GameRules> Ledger<R> {
    pub fn new(rules: &R, genesis: &GenesisRecord) -> Self {
        let state = GameState::initial(rules, genesis);
        let state_hash = state.hash(rules);
        let mut snapshots = BTreeMap::new();
        snapshots.insert(
            0,
            Snapshot {
                state: state.clone(),
                carried: Vec::new(),
            },
        );
        Self {
            game_id: genesis.game_id(),
            chains: ChainBook::new(
                genesis.chain_length,
                genesis.players.iter().map(|p| (p.id, p.chain_anchor)),
            ),
            genesis: genesis.clone(),
            state,
            state_hash,
            hashes: vec![state_hash],
            entries: Vec::new(),
            snapshots,
            rolls: BTreeMap::new(),
            next_roll_index: 1,
            carried: Vec::new(),
            pending_anchors: Vec::new(),
            anchor_msgs: BTreeMap::new(),
        }
    }

    // --- Queries ---------------------------------------------------------

    pub fn state(&self) -> &GameState<R::State> {
        &self.state
    }

    pub fn state_hash(&self) -> Hash {
        self.state_hash
    }

    /// Turns completed so far.
    pub fn turn(&self) -> Turn {
        self.state.turn
    }

    /// The turn being played.
    pub fn pending_turn(&self) -> Turn {
        self.state.turn + 1
    }

    pub fn hash_at(&self, turn: Turn) -> Option<Hash> {
        self.hashes.get(turn as usize).copied()
    }

    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    pub fn entry(&self, turn: Turn) -> Option<&LogEntry> {
        turn.checked_sub(1)
            .and_then(|i| self.entries.get(i as usize))
    }

    pub fn entries_from(&self, first: Turn) -> Vec<LogEntry> {
        let start = first.max(1) as usize - 1;
        self.entries.get(start..).unwrap_or(&[]).to_vec()
    }

    pub fn chains(&self) -> &ChainBook {
        &self.chains
    }

    pub fn next_roll_index(&self) -> RollIndex {
        self.next_roll_index
    }

    pub fn roll(&self, k: RollIndex) -> Option<&RollRecord> {
        self.rolls.get(&k)
    }

    pub fn pending_anchors(&self) -> &[SignedMessage] {
        &self.pending_anchors
    }

    pub fn anchor_msg(
        &self,
        player: PlayerId,
        first_roll_index: RollIndex,
    ) -> Option<&SignedMessage> {
        self.anchor_msgs.get(&(player, first_roll_index))
    }

    pub fn latest_snapshot(&self) -> Option<(Turn, &Snapshot<R::State>)> {
        self.snapshots.iter().next_back().map(|(t, s)| (*t, s))
    }

    /// The rolls of the turn being played, carried ones first: exactly the
    /// rolls its move must use.
    pub fn pending_roll_indexes(&self) -> Vec<RollIndex> {
        let turn = self.pending_turn();
        let mut v: BTreeSet<RollIndex> = self.carried.iter().copied().collect();
        v.extend(
            self.rolls
                .iter()
                .filter(|(_, r)| r.req.turn == turn)
                .map(|(k, _)| *k),
        );
        v.into_iter().collect()
    }

    /// The outcomes of the given rolls, if all have completed.
    pub fn outcomes(&self, indexes: &[RollIndex]) -> Result<Vec<Roll>, Rejection> {
        indexes
            .iter()
            .map(|k| match self.rolls.get(k).and_then(|r| r.seed) {
                Some(seed) => Ok(Roll { index: *k, seed }),
                None => Err(Rejection::RollsIncomplete),
            })
            .collect()
    }

    /// The ROLL and reveals of the given rolls, as proof.
    pub fn roll_evidence(&self, indexes: &[RollIndex]) -> Vec<SignedMessage> {
        let mut out = Vec::new();
        for k in indexes {
            if let Some(r) = self.rolls.get(k) {
                out.push(r.msg.clone());
                out.extend(r.reveals.values().cloned());
            }
        }
        out
    }

    // --- Dice --------------------------------------------------------------

    /// Accepts a NEW_ANCHOR. Returns false if it was already known.
    pub fn accept_anchor(&mut self, msg: &SignedMessage) -> Result<bool, ChainError> {
        let Some(a) = msg.as_anchor() else {
            return Err(ChainError::AnchorOutOfOrder);
        };
        let added = self
            .chains
            .add_anchor(msg.from, a.first_roll_index, a.anchor)?;
        if added {
            self.pending_anchors.push(msg.clone());
            self.anchor_msgs
                .insert((msg.from, a.first_roll_index), msg.clone());
        }
        Ok(added)
    }

    /// Accepts a ROLL for the turn being played. Returns false if it was
    /// already known.
    pub fn accept_roll(&mut self, rules: &R, msg: &SignedMessage) -> Result<bool, RollRejection> {
        let r = msg.as_roll().ok_or(RollRejection::NotARoll)?;
        if let Some(known) = self.rolls.get(&r.roll_index) {
            return if known.msg == *msg {
                Ok(false)
            } else {
                Err(RollRejection::Conflict)
            };
        }
        if r.game_id != self.game_id {
            return Err(RollRejection::WrongGame);
        }
        if roll_is_malformed(&self.genesis, msg.from, &r.participants) {
            return Err(RollRejection::Malformed);
        }
        if r.turn != self.pending_turn() {
            return Err(RollRejection::WrongTurn);
        }
        if r.roll_index > self.next_roll_index {
            return Err(RollRejection::Future);
        }
        if r.roll_index < self.next_roll_index {
            return Err(RollRejection::Stale);
        }
        if self.state.roller(rules) != Some(msg.from) {
            return Err(RollRejection::NotRoller);
        }
        if r.participants
            .iter()
            .any(|p| self.state.status(*p) != Some(PlayerStatus::Playing))
        {
            return Err(RollRejection::ParticipantNotPlaying);
        }
        let pending = self.pending_roll_indexes();
        if pending.len() as u64 >= self.state.roll_limit(rules) as u64 {
            return Err(RollRejection::TooManyRolls);
        }
        if pending
            .iter()
            .any(|k| !self.rolls.get(k).is_some_and(|r| r.is_complete()))
        {
            return Err(RollRejection::PreviousIncomplete);
        }
        self.rolls.insert(
            r.roll_index,
            RollRecord {
                msg: msg.clone(),
                req: r.clone(),
                reveals: BTreeMap::new(),
                seed: None,
            },
        );
        self.next_roll_index = r.roll_index + 1;
        Ok(true)
    }

    /// Accepts a DICE_REVEAL after checking its link against the player's
    /// chain. Returns the roll's outcome when this was its last link.
    pub fn accept_reveal(&mut self, msg: &SignedMessage) -> Result<Option<Roll>, RevealRejection> {
        let rv = msg.as_reveal().ok_or(RevealRejection::NotAReveal)?;
        let k = rv.roll_index;
        let rec = self.rolls.get(&k).ok_or(RevealRejection::UnknownRoll)?;
        if rv.turn != rec.req.turn || rv.game_id != self.game_id {
            return Err(RevealRejection::WrongTurn);
        }
        if !rec.req.participants.contains(&msg.from) {
            return Err(RevealRejection::NotParticipant);
        }
        if let Some(prev) = rec.reveals.get(&msg.from) {
            return if prev == msg {
                Ok(None)
            } else {
                Err(RevealRejection::Conflict)
            };
        }
        self.chains
            .check(msg.from, k, &rv.link)
            .map_err(RevealRejection::Chain)?;
        self.chains.record(msg.from, k, rv.link);
        let rec = self.rolls.get_mut(&k).expect("checked above");
        rec.reveals.insert(msg.from, msg.clone());
        if rec.reveals.len() == rec.req.participants.len() {
            let links: Vec<Hash> = rec
                .reveals
                .values()
                .map(|m| m.as_reveal().expect("only reveals are stored").link)
                .collect();
            let seed = combine_links(&links, &self.game_id, k);
            rec.seed = Some(seed);
            return Ok(Some(Roll { index: k, seed }));
        }
        Ok(None)
    }

    // --- Turns -------------------------------------------------------------

    /// The outcomes a proposal uses, after checking it lists exactly the
    /// rolls of the turn being played (none for rulings other than a bot's
    /// turn).
    pub fn proposal_rolls(&self, proposal: &SignedMessage) -> Result<Vec<Roll>, Rejection> {
        let listed = proposal.proposal_rolls();
        let plays = EntryKind::of(proposal)
            .ok_or(Rejection::NotAProposal)?
            .plays();
        if !plays {
            return if listed.is_empty() {
                Ok(Vec::new())
            } else {
                Err(Rejection::WrongRolls)
            };
        }
        if listed.iter().any(|k| !self.rolls.contains_key(k)) {
            // A ROLL we have not seen yet: wait for it.
            return Err(Rejection::RollsIncomplete);
        }
        let expected = self.pending_roll_indexes();
        if listed != expected.as_slice() {
            if let Some(k) = expected.iter().find(|k| !listed.contains(k)) {
                return Err(Rejection::OmittedRoll(*k));
            }
            return Err(Rejection::WrongRolls);
        }
        self.outcomes(listed)
    }

    /// The state a proposal would lead to, and its hash.
    pub fn evaluate(
        &self,
        rules: &R,
        proposal: &SignedMessage,
    ) -> Result<(GameState<R::State>, Hash), Rejection> {
        let rolls = self.proposal_rolls(proposal)?;
        let next = transition(
            rules,
            &self.genesis,
            &self.game_id,
            &self.state,
            &self.state_hash,
            proposal,
            &rolls,
        )?;
        let hash = next.hash(rules);
        Ok((next, hash))
    }

    /// Appends the turn being played to the log, decided by `proposal`.
    pub fn commit(
        &mut self,
        rules: &R,
        proposal: SignedMessage,
        next: GameState<R::State>,
        next_hash: Hash,
        acks: Vec<SignedMessage>,
    ) -> &LogEntry {
        let indexes = self.pending_roll_indexes();
        let entry = LogEntry {
            turn: self.pending_turn(),
            rolls: self.roll_evidence(&indexes),
            anchors: std::mem::take(&mut self.pending_anchors),
            proposal,
            acks,
            state_hash: next_hash,
        };
        self.push(rules, entry, next, &indexes)
    }

    fn push(
        &mut self,
        rules: &R,
        entry: LogEntry,
        next: GameState<R::State>,
        indexes: &[RollIndex],
    ) -> &LogEntry {
        let kind = EntryKind::of(&entry.proposal).expect("entries hold proposals");
        let before = self.state.active(rules);
        let after = next.active(rules);
        self.carried = if !kind.plays() && after.is_some() && before == after {
            indexes
                .iter()
                .copied()
                .filter(|k| self.rolls.get(k).is_some_and(|r| r.is_complete()))
                .collect()
        } else {
            Vec::new()
        };
        self.state_hash = entry.state_hash;
        self.hashes.push(entry.state_hash);
        self.state = next;
        let turn = entry.turn;
        self.entries.push(entry);
        if turn.is_multiple_of(SNAPSHOT_EVERY) {
            self.snapshots.insert(
                turn,
                Snapshot {
                    state: self.state.clone(),
                    carried: self.carried.clone(),
                },
            );
        }
        self.entries.last().expect("just pushed")
    }

    /// Checks one logged entry in full and appends it: signatures, anchors,
    /// dice links, the move, the state hash and the ACKs. Returns the
    /// players whose ACK matches.
    pub fn replay(&mut self, rules: &R, entry: &LogEntry) -> Result<BTreeSet<PlayerId>, LogError> {
        let t = entry.turn;
        if t != self.pending_turn() {
            return Err(LogError::WrongTurn {
                expected: self.pending_turn(),
                got: t,
            });
        }
        let genesis = self.genesis.clone();
        let game_id = self.game_id;
        let genuine = |m: &SignedMessage| m.body.game_id() == &game_id && m.verify(&genesis);
        for a in &entry.anchors {
            if !genuine(a) {
                return Err(LogError::BadSignature(t));
            }
            self.accept_anchor(a).map_err(|e| LogError::Anchor(t, e))?;
        }
        for m in &entry.rolls {
            if !genuine(m) {
                return Err(LogError::BadSignature(t));
            }
            match &m.body {
                Body::Roll(_) => {
                    self.accept_roll(rules, m)
                        .map_err(|e| LogError::Roll(t, e))?;
                }
                Body::DiceReveal(_) => {
                    self.accept_reveal(m).map_err(|e| LogError::Reveal(t, e))?;
                }
                _ => {
                    return Err(LogError::BadMessage(
                        t,
                        "a dice message is neither ROLL nor reveal",
                    ))
                }
            }
        }
        if !genuine(&entry.proposal) {
            return Err(LogError::BadSignature(t));
        }
        let (next, hash) = self
            .evaluate(rules, &entry.proposal)
            .map_err(|e| LogError::Rejected(t, e))?;
        if hash != entry.state_hash {
            return Err(LogError::StateHashMismatch(t));
        }
        let mut ackers = BTreeSet::new();
        for a in &entry.acks {
            let Some(ack) = a.as_ack() else {
                return Err(LogError::BadAck(t));
            };
            if !genuine(a) || ack.turn != t || ack.state_hash != hash || !ackers.insert(a.from) {
                return Err(LogError::BadAck(t));
            }
        }
        ackers.retain(|p| matches!(next.status(*p), Some(s) if s != PlayerStatus::Forfeited));
        let indexes = self.pending_roll_indexes();
        self.pending_anchors.retain(|m| !entry.anchors.contains(m));
        self.push(rules, entry.clone(), next, &indexes);
        Ok(ackers)
    }

    /// Restores an entry from this peer's own disk without re-running it:
    /// used for the entries a trusted snapshot already covers.
    fn restore_trusted(&mut self, entry: &LogEntry) {
        for a in &entry.anchors {
            if let Some(na) = a.as_anchor() {
                let _ = self
                    .chains
                    .add_anchor(a.from, na.first_roll_index, na.anchor);
                self.anchor_msgs
                    .insert((a.from, na.first_roll_index), a.clone());
            }
        }
        for m in &entry.rolls {
            match &m.body {
                Body::Roll(r) => {
                    self.rolls
                        .entry(r.roll_index)
                        .or_insert_with(|| RollRecord {
                            msg: m.clone(),
                            req: r.clone(),
                            reveals: BTreeMap::new(),
                            seed: None,
                        });
                    self.next_roll_index = self.next_roll_index.max(r.roll_index + 1);
                }
                Body::DiceReveal(rv) => {
                    self.chains.record(m.from, rv.roll_index, rv.link);
                    if let Some(rec) = self.rolls.get_mut(&rv.roll_index) {
                        rec.reveals.insert(m.from, m.clone());
                        if rec.reveals.len() == rec.req.participants.len() {
                            let links: Vec<Hash> = rec
                                .reveals
                                .values()
                                .filter_map(|m| m.as_reveal().map(|r| r.link))
                                .collect();
                            rec.seed = Some(combine_links(&links, &self.game_id, rv.roll_index));
                        }
                    }
                }
                _ => {}
            }
        }
        self.hashes.push(entry.state_hash);
        self.entries.push(entry.clone());
    }

    /// Rebuilds a ledger from a log, checking every entry from the genesis
    /// record (or from a snapshot whose hash the log confirms).
    ///
    /// Every entry needs ACKs from a majority of the players still in the
    /// game, except one followed by a ruling that the missing player let the
    /// ACK timeout pass (two players), and, with `open_tail`, the last one:
    /// a peer writes its entry to disk before the others have acknowledged.
    pub fn from_log(
        rules: &R,
        genesis: &GenesisRecord,
        entries: &[LogEntry],
        snapshot: Option<(Turn, Snapshot<R::State>)>,
        open_tail: bool,
    ) -> Result<Self, LogError> {
        let mut ledger = Self::new(rules, genesis);
        let mut start = 0usize;
        if let Some((turn, snap)) = snapshot {
            let t = turn as usize;
            let trusted = t > 0
                && t <= entries.len()
                && snap.state.turn == turn
                && entries[t - 1].state_hash == snap.state.hash(rules);
            if trusted {
                for e in &entries[..t] {
                    if e.turn != ledger.entries.len() as Turn + 1 {
                        return Err(LogError::WrongTurn {
                            expected: ledger.entries.len() as Turn + 1,
                            got: e.turn,
                        });
                    }
                    ledger.restore_trusted(e);
                }
                ledger.state_hash = entries[t - 1].state_hash;
                ledger.state = snap.state.clone();
                ledger.carried = snap.carried.clone();
                ledger.snapshots.insert(turn, snap);
                start = t;
            }
        }
        let mut short: Option<(Turn, BTreeSet<PlayerId>)> = None;
        for e in &entries[start..] {
            if let Some((t, ackers)) = short.take() {
                let excused = matches!(
                    &e.proposal.body,
                    Body::Ruling(r) if matches!(r.ruling, Ruling::Timeout { player, owed: Owed::Ack } if !ackers.contains(&player))
                );
                if !excused {
                    return Err(LogError::NoQuorum(t));
                }
            }
            let ackers = ledger.replay(rules, e)?;
            if ackers.len() < ledger.state.quorum() {
                short = Some((e.turn, ackers));
            }
        }
        if let Some((t, _)) = short {
            if !open_tail {
                return Err(LogError::NoQuorum(t));
            }
        }
        Ok(ledger)
    }

    /// The state after `turn`, replayed from the nearest snapshot.
    pub fn state_at(&self, rules: &R, turn: Turn) -> Option<GameState<R::State>> {
        if turn == self.state.turn {
            return Some(self.state.clone());
        }
        if turn > self.state.turn {
            return None;
        }
        let (&from, snap) = self.snapshots.range(..=turn).next_back()?;
        let mut state = snap.state.clone();
        let mut hash = self.hashes[from as usize];
        for t in from + 1..=turn {
            let e = self.entry(t)?;
            let rolls = self.outcomes(e.proposal.proposal_rolls()).ok()?;
            state = transition(
                rules,
                &self.genesis,
                &self.game_id,
                &state,
                &hash,
                &e.proposal,
                &rolls,
            )
            .ok()?;
            hash = e.state_hash;
        }
        Some(state)
    }

    /// The anchors and dice messages of the turn in progress that no log
    /// entry holds yet, for a peer catching up.
    pub fn pending_messages(&self) -> Vec<SignedMessage> {
        let mut out: Vec<SignedMessage> = self.pending_anchors.clone();
        out.extend(self.roll_evidence(&self.pending_roll_indexes()));
        out
    }
}
