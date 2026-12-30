//! What is only known for the turn in progress.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// What the player whose turn it is still has to do or cannot do, and what they
/// have done.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct TurnState {
    /// The moves still due for captures and goals, and the one being used.
    pub(super) bonuses: Vec<Bonus>,
    pub(super) bonus: Option<Bonus>,
    /// [`AGAIN_ROLL`](super::model::AGAIN_ROLL)s in this turn.
    #[serde(rename = "again")]
    pub(super) sixes: u32,
    /// The last roll gives another.
    pub(super) encore: bool,
    /// More rolls due, and whether their 6s are just a number.
    pub(super) extra: Vec<bool>,
    pub(super) quiet: bool,
    /// The pawn last moved, banked on or passed the key to in this turn.
    pub(super) last_used: Option<usize>,
    pub(super) bind: Option<Bind>,
    /// Parts of a roll still to spend.
    pub(super) rests: Vec<(u32, Option<Bind>)>,
    /// Moves a foe has just undone, which cannot be repeated.
    pub(super) barred: Vec<(usize, usize)>,
    pub(super) memory: TurnMemory,
}

impl TurnState {
    /// The first turn, of a team with some `pawns`, all at home.
    pub(super) fn first(pawns: usize) -> Self {
        Self {
            memory: TurnMemory {
                start: vec![None; pawns],
                ..TurnMemory::default()
            },
            ..Self::default()
        }
    }

    /// The next turn, `gifted` if an ability gave it. The bonus moves that are
    /// still due go on.
    pub(super) fn next(&mut self, gifted: bool) {
        *self = Self {
            bonuses: std::mem::take(&mut self.bonuses),
            bonus: self.bonus,
            memory: TurnMemory {
                gifted,
                ..TurnMemory::default()
            },
            ..Self::default()
        };
    }
}

/// A move of 20 or 10 still due.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Bonus {
    pub(super) n: u32,
    /// The pawn that earned it.
    pub(super) earner: usize,
    /// For a capture, not for the goal.
    pub(super) capture: bool,
    /// Only the earner can use it.
    pub(super) own: bool,
}

/// What has happened in the turn.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct TurnMemory {
    /// Its team plays again after this turn.
    pub(super) again: bool,
    /// This is a turn an ability gave.
    pub(super) gifted: bool,
    /// Turn rolls so far.
    pub(super) rolls: u32,
    /// Pawns a roll was used on.
    pub(super) used: BTreeSet<usize>,
    pub(super) moved: BTreeSet<usize>,
    pub(super) captors: BTreeSet<usize>,
    /// Where the team was.
    pub(super) start: Vec<Option<usize>>,
    /// What was done at the end of the turn is done.
    pub(super) ended: bool,
    /// Its team has done something, even before rolling.
    #[serde(default)]
    pub(super) acted: bool,
    /// Things an automatic player has done.
    pub(super) choices: u32,
}

/// A roll that can only be spent in some way.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Bind {
    /// Only on this pawn, if any.
    pub(super) pawn: Option<usize>,
    pub(super) what: Only,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Only {
    Any,
    Move,
    Pass,
    NoMove,
    NoBank,
    NoPass,
}
