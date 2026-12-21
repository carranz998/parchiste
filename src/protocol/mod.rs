//! Peer-to-peer turn-based game protocol.
//!
//! Every peer keeps its own copy of the game state and keeps it identical by
//! applying the same moves in the same order (deterministic lockstep): peers
//! send each other moves, never the state. The turn order gives every move
//! its place, so normal play needs no consensus protocol.
//!
//! - 2 or more players, one peer per player, each connected to every other
//!   peer over TCP ([`net`]).
//! - Turn-based play with no real-time requirement.
//! - No single machine is trusted: every message is signed with Ed25519,
//!   every peer checks every move, and cheating is caught with signed proof
//!   ([`proof`]).
//! - Game logic is integer-only and deterministic ([`rules::GameRules`]).
//! - Every dice roll combines a hash-chain link from every connected player
//!   ([`dice`]).
//! - No hidden information: every peer holds the full state.
//!
//! The pieces:
//!
//! - [`codec`]: canonical bytes for everything hashed or signed;
//! - [`genesis`]: the record every player signs before turn 1, which fixes
//!   the game ID;
//! - [`message`]: HELLO, MOVE, ACK, ROLL, DICE_REVEAL, NEW_ANCHOR, HEARTBEAT,
//!   SYNC_REQUEST, SYNC_RESPONSE, CHEAT_REPORT and VOTE, plus RULING, the
//!   entry that takes a turn's place for a timeout, a cheat, a vote, a bot's
//!   move or a player's return;
//! - [`state`]: the hashed state and the one function that changes it;
//! - [`ledger`]: the signed log and its replay;
//! - [`peer`]: one player's peer, without I/O;
//! - [`store`]: the log and secrets on disk;
//! - [`net`]: the TCP transport.

pub mod codec;
pub mod crypto;
pub mod dice;
pub mod genesis;
pub mod ledger;
pub mod message;
pub mod net;
pub mod peer;
pub mod proof;
pub mod rules;
pub mod state;
pub mod store;

#[cfg(test)]
mod tests;

pub use crypto::{Hash, KeyPair, PublicKey, Signature};
pub use dice::Roll;
pub use genesis::{
    GameSettings, GenesisPlayer, GenesisRecord, PlayerSecrets, SignedGenesis, TimeoutRule,
};
pub use message::{LogEntry, SignedMessage, VoteChoice};
pub use peer::{Event, GameEnd, Outgoing, Peer, PeerConfig, PeerError};
pub use rules::{GameRules, RuleViolation};
pub use state::{genesis_record, EntryKind, GameState, PlayerStatus};
pub use store::{FileStore, LogStore, MemoryStore, SavedGame};

/// A player's ID, as listed in the genesis record.
pub type PlayerId = u32;
/// A turn number: turn `t` is the `t`-th entry of the log. Turn 0 is the
/// genesis state.
pub type Turn = u64;
/// The index of a dice roll, counting every roll of the game from 1.
pub type RollIndex = u64;

/// Version of this protocol, in the genesis record.
pub const PROTOCOL_VERSION: u32 = 1;
/// A player commits to a fresh dice chain when this many links of its
/// current one remain.
pub const RENEW_WHEN_LINKS_REMAIN: u64 = 100;
/// Turns between snapshots of the full state.
pub const SNAPSHOT_EVERY: Turn = 50;
