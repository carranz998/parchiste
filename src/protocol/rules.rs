//! The game's rules, as the protocol sees them.
//!
//! The protocol never looks inside a game: it hands each move to
//! [`GameRules::apply`] with the dice the players rolled together, and hashes
//! the result. That function must give the same state, bit for bit, on every
//! machine:
//!
//! - integers only, fixed width, and a move that would overflow is refused
//!   (`checked_*` arithmetic), never wrapped;
//! - no floating point: fractions are scaled integers;
//! - collections iterated in a defined order (`BTreeMap`, sorted `Vec`), never
//!   a `HashMap`;
//! - no clocks, local random numbers or machine-specific values: only moves
//!   and agreed dice change the state.

use std::fmt;

use super::codec::{DecodeResult, Decoder, Encoder};
use super::dice::Roll;
use super::PlayerId;

/// Why the rules refuse a move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleViolation(pub String);

impl fmt::Display for RuleViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RuleViolation {}

/// A deterministic turn-based game.
pub trait GameRules {
    /// The whole game state. Every peer holds all of it: no hidden
    /// information.
    type State: Clone + fmt::Debug;

    /// Peers exchange this on connect and refuse to play with another one.
    fn rules_version(&self) -> u32;

    /// The state before turn 1.
    fn initial_state(&self, turn_order: &[PlayerId]) -> Self::State;

    /// The state's canonical bytes: fields in a fixed order, integers as
    /// fixed-width big-endian, collections sorted. They are hashed.
    fn encode_state(&self, state: &Self::State, e: &mut Encoder);

    /// Reads what [`encode_state`](Self::encode_state) wrote (snapshots).
    fn decode_state(&self, d: &mut Decoder) -> DecodeResult<Self::State>;

    /// Whose turn it is, or `None` once the game is over.
    fn active_player(&self, state: &Self::State) -> Option<PlayerId>;

    /// How many dice rolls the active player may start this turn. Every roll
    /// started must be used by the move, so a player cannot keep the roll it
    /// likes best.
    fn max_rolls(&self, state: &Self::State) -> u32;

    /// `new_state = apply(state, move, rolls)`, for the active `player`.
    fn apply(
        &self,
        state: &Self::State,
        player: PlayerId,
        move_data: &[u8],
        rolls: &[Roll],
    ) -> Result<Self::State, RuleViolation>;

    /// The active `player` lets its turn go without playing.
    fn pass_turn(&self, state: &Self::State, player: PlayerId) -> Self::State;

    /// `player` leaves the game; it must never be the active player again.
    fn forfeit(&self, state: &Self::State, player: PlayerId) -> Self::State;

    /// Rolls a bot needs before it moves for `player`.
    fn bot_rolls(&self, state: &Self::State, _player: PlayerId) -> u32 {
        self.max_rolls(state)
    }

    /// The move a bot plays for `player`. Every peer computes the same one,
    /// so no single machine controls it. It must be legal.
    fn bot_move(&self, state: &Self::State, player: PlayerId, rolls: &[Roll]) -> Vec<u8>;
}
