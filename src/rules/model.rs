//! What the rules talk about: the pawns, what can be done with them and what the
//! game waits for.

use serde::{Deserialize, Serialize};

use super::catalog::AbilityRef;

/// The roll that brings a pawn out.
pub const SPAWN_ROLL: u32 = 5;
/// The roll that gives another one.
pub(super) const AGAIN_ROLL: u32 = 6;
/// What an [`AGAIN_ROLL`] is worth to a team with no pawns at home.
pub(super) const FULL_WORTH: u32 = 7;
/// This many [`AGAIN_ROLL`]s in one turn send the last pawn used home.
pub(super) const AGAIN_LIMIT: u32 = 3;
/// Squares to move after capturing a pawn.
pub(super) const CAPTURE_BONUS: u32 = 20;
/// Squares to move after getting a pawn to the goal.
pub(super) const GOAL_BONUS: u32 = 10;
/// The most pawns on one square, except the goal.
pub(super) const SQUARE_CAPACITY: usize = 2;
/// Pawns of a player in the tests, unless they say otherwise.
#[cfg(test)]
pub const PAWN_COUNT: usize = 4;
/// In place of a pawn's number, for what affects a whole team.
pub(super) const TEAM: usize = usize::MAX;

/// A pawn: its player and its place in the team.
pub type Who = (usize, usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pawn {
    /// Steps from its start square (see [`Board::advance`](crate::board::Board::advance)); `None` at home.
    pub progress: Option<usize>,
    /// Points banked on it. Only some abilities let it hold as many as
    /// the key costs.
    pub points: u32,
    /// true for the carrier. A team has at most one, but for one ability.
    pub has_key: bool,
    /// true once it has done a full lap since it came out: see
    /// [`Match::has_lapped`](super::Match::has_lapped).
    pub lapped: bool,
    /// Times it went back past its start before its first lap: the squares up to
    /// its start again are not a lap.
    pub behind: u32,
}

/// Every pawn, by player. All have the same number, [`Match::pawn_count`](super::Match::pawn_count).
pub type Pawns = Vec<Vec<Pawn>>;

/// Something the player whose turn it is can do, on their own pawns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Spends the roll, or a bonus, to move a pawn.
    Move(usize),
    /// Spends the roll to add its value as points to a pawn.
    Bank(usize),
    /// Spends the roll to send the key to a pawn.
    Pass(usize),
    /// Gives a pawn's key, or else all its points, to one on the same square.
    /// Free.
    Give { from: usize, to: usize },
    /// Stops waiting for a free action when there is nothing else to do.
    Continue,
    /// Rolls, when an ability could be used first.
    Roll,
    /// Moves a pawn in another way, thanks to an ability.
    Step {
        pawn: usize,
        ability: AbilityRef,
        to: usize,
    },
    /// Brings a pawn out, when the roll does not force it.
    ComeOut(usize),
    /// Uses a pawn's ability.
    Use { pawn: usize, ability: AbilityRef },
}

impl Action {
    /// true for what the rules allow without abilities.
    pub fn is_plain(self) -> bool {
        !matches!(
            self,
            Self::ComeOut(_) | Self::Use { .. } | Self::Step { .. }
        )
    }
}

/// What the game waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// The abilities, before the first turn.
    Draft,
    /// A roll.
    Roll,
    /// An action that spends `value`: the roll, or a bonus, which only moves.
    Spend { value: u32, bonus: bool },
    /// The end of the turn, which the player can put off for free actions.
    End,
    /// Nothing: the player whose turn it is has won.
    Over,
}

/// One pawn changing place, to animate it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Walk {
    pub player: usize,
    pub pawn: usize,
    /// Every place it walks through, as [`Pawn::progress`], the last one too.
    /// Empty when it flies out of home, back to it or anywhere.
    pub path: Vec<usize>,
    /// Every pawn, before and after.
    pub before: Pawns,
    pub after: Pawns,
}

/// Rolls one die.
pub type Die<'a> = &'a mut dyn FnMut() -> u32;
