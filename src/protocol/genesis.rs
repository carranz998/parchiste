//! The genesis record every player signs before turn 1, and each player's
//! own secrets.
//!
//! The record fixes everything no player may change mid-game: protocol and
//! rules versions, the players and their public keys, the turn order, the
//! timeouts and the rule for a timed-out turn, each dice-chain anchor and the
//! initial state hash. The game ID is the SHA-256 of its canonical bytes, and
//! every later message carries it.

use std::collections::BTreeSet;
use std::fmt;

use super::codec::{Canonical, DecodeError, DecodeResult, Decoder, Encoder};
use super::crypto::{sha256, verify, KeyPair, PublicKey, Signature};
use super::dice::HashChain;
use super::{Hash, PlayerId, RollIndex, PROTOCOL_VERSION, RENEW_WHEN_LINKS_REMAIN};

const GENESIS_SIG_DOMAIN: &[u8] = b"p2p-turn/genesis-signature/v1";

/// What happens when the active player lets the turn timeout pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeoutRule {
    /// This turn passes; the player keeps playing afterwards.
    Pass,
    /// The turn passes and the player's later turns are skipped until it
    /// returns.
    Skip,
    /// The player forfeits.
    Forfeit,
}

impl TimeoutRule {
    fn tag(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Skip => 1,
            Self::Forfeit => 2,
        }
    }

    fn from_tag(t: u8) -> DecodeResult<Self> {
        match t {
            0 => Ok(Self::Pass),
            1 => Ok(Self::Skip),
            2 => Ok(Self::Forfeit),
            _ => Err(DecodeError("unknown timeout rule")),
        }
    }
}

/// A player as the genesis record lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenesisPlayer {
    pub id: PlayerId,
    pub public_key: PublicKey,
    /// `x_L` of the player's first dice chain.
    pub chain_anchor: Hash,
}

/// The timeouts and chain length of a game, chosen before it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameSettings {
    pub turn_timeout_ms: u64,
    pub reveal_timeout_ms: u64,
    pub timeout_rule: TimeoutRule,
    /// L: rolls covered by each dice chain.
    pub chain_length: u64,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            turn_timeout_ms: 10 * 60 * 1000,
            reveal_timeout_ms: 30 * 1000,
            timeout_rule: TimeoutRule::Pass,
            chain_length: 10_000,
        }
    }
}

/// The contents every player signs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenesisRecord {
    pub protocol_version: u32,
    pub rules_version: u32,
    /// Sorted by ascending ID.
    pub players: Vec<GenesisPlayer>,
    /// Who plays first, second, …: every player exactly once.
    pub turn_order: Vec<PlayerId>,
    pub turn_timeout_ms: u64,
    pub reveal_timeout_ms: u64,
    pub timeout_rule: TimeoutRule,
    pub chain_length: u64,
    pub initial_state_hash: Hash,
}

/// Why a genesis record is not acceptable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenesisError {
    WrongProtocolVersion(u32),
    TooFewPlayers,
    PlayersNotSorted,
    BadTurnOrder,
    ZeroTimeout,
    ChainTooShort { min: u64 },
    MissingSignature(PlayerId),
    BadSignature(PlayerId),
    UnknownSigner(PlayerId),
    WrongInitialState,
    WrongRulesVersion { ours: u32, theirs: u32 },
}

impl fmt::Display for GenesisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongProtocolVersion(v) => write!(f, "protocol version {v} is not supported"),
            Self::TooFewPlayers => write!(f, "a game needs at least two players"),
            Self::PlayersNotSorted => write!(f, "players must be listed by ascending, unique ID"),
            Self::BadTurnOrder => write!(f, "the turn order must list every player once"),
            Self::ZeroTimeout => write!(f, "timeouts must be positive"),
            Self::ChainTooShort { min } => {
                write!(f, "dice chains must cover more than {min} rolls")
            }
            Self::MissingSignature(p) => write!(f, "player {p} has not signed the genesis record"),
            Self::BadSignature(p) => write!(f, "player {p}'s genesis signature is invalid"),
            Self::UnknownSigner(p) => write!(f, "player {p} is not in the genesis record"),
            Self::WrongInitialState => {
                write!(f, "the initial state hash does not match these rules")
            }
            Self::WrongRulesVersion { ours, theirs } => {
                write!(
                    f,
                    "the record uses rules version {theirs}, these rules are {ours}"
                )
            }
        }
    }
}

impl std::error::Error for GenesisError {}

impl GenesisRecord {
    /// The game ID: SHA-256 of the record's canonical bytes.
    pub fn game_id(&self) -> Hash {
        sha256(&[&self.to_bytes()])
    }

    pub fn player(&self, id: PlayerId) -> Option<&GenesisPlayer> {
        self.players
            .binary_search_by_key(&id, |p| p.id)
            .ok()
            .map(|i| &self.players[i])
    }

    pub fn player_ids(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.players.iter().map(|p| p.id)
    }

    /// Checks the record's own consistency.
    pub fn validate(&self) -> Result<(), GenesisError> {
        if self.protocol_version != PROTOCOL_VERSION {
            return Err(GenesisError::WrongProtocolVersion(self.protocol_version));
        }
        if self.players.len() < 2 {
            return Err(GenesisError::TooFewPlayers);
        }
        if self.players.windows(2).any(|w| w[0].id >= w[1].id) {
            return Err(GenesisError::PlayersNotSorted);
        }
        let order: BTreeSet<_> = self.turn_order.iter().copied().collect();
        let ids: BTreeSet<_> = self.player_ids().collect();
        if order.len() != self.turn_order.len() || order != ids {
            return Err(GenesisError::BadTurnOrder);
        }
        if self.turn_timeout_ms == 0 || self.reveal_timeout_ms == 0 {
            return Err(GenesisError::ZeroTimeout);
        }
        if self.chain_length <= RENEW_WHEN_LINKS_REMAIN {
            return Err(GenesisError::ChainTooShort {
                min: RENEW_WHEN_LINKS_REMAIN,
            });
        }
        Ok(())
    }

    fn signing_bytes(&self) -> Vec<u8> {
        [GENESIS_SIG_DOMAIN, &self.game_id()].concat()
    }

    /// This player's signature of the record, to send to the others.
    pub fn sign(&self, key: &KeyPair) -> Signature {
        key.sign(&self.signing_bytes())
    }
}

impl Canonical for GenesisRecord {
    fn encode(&self, e: &mut Encoder) {
        e.u32(self.protocol_version).u32(self.rules_version);
        e.list(&self.players, |e, p| {
            e.u32(p.id).fixed(&p.public_key).hash(&p.chain_anchor);
        });
        e.list(&self.turn_order, |e, p| {
            e.u32(*p);
        });
        e.u64(self.turn_timeout_ms)
            .u64(self.reveal_timeout_ms)
            .u8(self.timeout_rule.tag())
            .u64(self.chain_length)
            .hash(&self.initial_state_hash);
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        Ok(Self {
            protocol_version: d.u32()?,
            rules_version: d.u32()?,
            players: d.list(|d| {
                Ok(GenesisPlayer {
                    id: d.u32()?,
                    public_key: d.array()?,
                    chain_anchor: d.hash()?,
                })
            })?,
            turn_order: d.list(|d| d.u32())?,
            turn_timeout_ms: d.u64()?,
            reveal_timeout_ms: d.u64()?,
            timeout_rule: TimeoutRule::from_tag(d.u8()?)?,
            chain_length: d.u64()?,
            initial_state_hash: d.hash()?,
        })
    }
}

/// The genesis record with every player's signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedGenesis {
    pub record: GenesisRecord,
    /// Sorted by player ID.
    pub signatures: Vec<(PlayerId, Signature)>,
}

impl SignedGenesis {
    pub fn unsigned(record: GenesisRecord) -> Self {
        Self {
            record,
            signatures: Vec::new(),
        }
    }

    pub fn game_id(&self) -> Hash {
        self.record.game_id()
    }

    /// Adds a player's signature after checking it.
    pub fn add_signature(&mut self, player: PlayerId, sig: Signature) -> Result<(), GenesisError> {
        let p = self
            .record
            .player(player)
            .ok_or(GenesisError::UnknownSigner(player))?;
        if !verify(&p.public_key, &self.record.signing_bytes(), &sig) {
            return Err(GenesisError::BadSignature(player));
        }
        self.signatures.retain(|(id, _)| *id != player);
        self.signatures.push((player, sig));
        self.signatures.sort_by_key(|(id, _)| *id);
        Ok(())
    }

    /// Checks the record and that every player, and only they, signed it.
    pub fn verify(&self) -> Result<(), GenesisError> {
        self.record.validate()?;
        let msg = self.record.signing_bytes();
        for (id, sig) in &self.signatures {
            let p = self
                .record
                .player(*id)
                .ok_or(GenesisError::UnknownSigner(*id))?;
            if !verify(&p.public_key, &msg, sig) {
                return Err(GenesisError::BadSignature(*id));
            }
        }
        for p in &self.record.players {
            if !self.signatures.iter().any(|(id, _)| *id == p.id) {
                return Err(GenesisError::MissingSignature(p.id));
            }
        }
        Ok(())
    }
}

impl Canonical for SignedGenesis {
    fn encode(&self, e: &mut Encoder) {
        self.record.encode(e);
        e.list(&self.signatures, |e, (id, sig)| {
            e.u32(*id).fixed(sig);
        });
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        Ok(Self {
            record: GenesisRecord::decode(d)?,
            signatures: d.list(|d| Ok((d.u32()?, d.array()?)))?,
        })
    }
}

/// What only one player knows: its signing key and its dice-chain secrets.
/// Kept on that player's disk, readable only by it.
#[derive(Clone, Debug)]
pub struct PlayerSecrets {
    pub player: PlayerId,
    pub key: KeyPair,
    /// Oldest first.
    pub chains: Vec<HashChain>,
}

impl PlayerSecrets {
    /// A fresh key pair and a first chain covering rolls `1..=chain_length`.
    pub fn generate(player: PlayerId, chain_length: u64) -> Self {
        Self {
            player,
            key: KeyPair::generate(),
            chains: vec![HashChain::generate(player, 0, chain_length)],
        }
    }

    /// The player as the genesis record lists it.
    pub fn genesis_player(&self) -> GenesisPlayer {
        GenesisPlayer {
            id: self.player,
            public_key: self.key.public(),
            chain_anchor: self.chains[0].anchor(),
        }
    }

    pub fn chain_for(&self, k: RollIndex) -> Option<&HashChain> {
        self.chains.iter().find(|c| c.covers(k))
    }
}

impl Canonical for PlayerSecrets {
    fn encode(&self, e: &mut Encoder) {
        e.u32(self.player).fixed(&self.key.secret());
        e.list(&self.chains, |e, c| {
            e.u64(c.base()).u64(c.length()).hash(&c.secret());
        });
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        let player = d.u32()?;
        let key = KeyPair::from_secret(d.array()?);
        let chains = d.list(|d| {
            let base = d.u64()?;
            let length = d.u64()?;
            let secret = d.hash()?;
            if length == 0 || length > 10_000_000 {
                return Err(DecodeError("chain length out of range"));
            }
            Ok(HashChain::from_secret(player, base, secret, length))
        })?;
        if chains.is_empty() {
            return Err(DecodeError("no dice chain"));
        }
        Ok(Self {
            player,
            key,
            chains,
        })
    }
}
