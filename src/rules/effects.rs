//! What abilities leave behind: markers on the board, and effects on pawns that
//! last for some time.

use serde::{Deserialize, Serialize};

use super::catalog;
use super::changes::Marker;
use super::model::Who;

/// A marker an ability left on a square of the track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    /// The ability it belongs to.
    pub ability: u16,
    pub by: Who,
    /// Its square, along the ring.
    pub cell: usize,
    /// It goes when this player's turn starts.
    pub(super) until: Option<usize>,
}

impl Token {
    pub fn name(&self) -> &'static str {
        catalog::get(self.ability).name
    }

    /// What it does.
    pub(super) fn marker(&self) -> Option<Marker> {
        catalog::get(self.ability).parts.marker
    }
}

/// What an effect does while it lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Kind {
    /// Nobody captures it.
    Shield,
    NoMove,
    NoBank,
    /// Its team cannot pass the key.
    NoPass,
    /// Its next move with a roll goes back.
    Confused,
    /// Its team skips that turn.
    Skip,
    /// It blocks like a barrier.
    Wall,
    /// The team of who marked it captures it from one square away too.
    Prey,
    /// Its team's gate is shut.
    Shut,
    /// It cannot use its ability.
    Mute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum End {
    /// When this player's turn starts.
    Start(usize),
    /// It only works in one turn of a player, by its number.
    Turn(usize, u32),
    /// With the turn in progress.
    Now,
    Never,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Effect {
    pub(super) kind: Kind,
    pub(super) who: Who,
    pub(super) by: Who,
    pub(super) ability: u16,
    pub(super) end: End,
}
