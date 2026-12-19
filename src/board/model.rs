//! Data types for board positions and squares.

use serde::Serialize;

/// One player's row: who they are and where they start and leave the track.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    /// Row number, 0 to N − 1.
    pub index: usize,
    pub id: String,
    pub name: String,
    /// Track index of the start square.
    pub start: usize,
    /// Track index of the entry square, the last square of the player's row.
    pub entry: usize,
}

/// A square of the shared track. `index` is h = row × L + column.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct TrackSquare {
    pub index: usize,
    pub row: usize,
    pub column: usize,
    pub safe: bool,
    /// The player who starts here, if any.
    pub start_of: Option<usize>,
    /// The player who turns into their hallway here, if any.
    pub entry_of: Option<usize>,
}

/// A square of a player's hallway. `step` counts from the entry: 1 is the
/// first hallway square, G (steps from entry to goal) is the goal.
#[derive(Clone, Debug, Serialize, PartialEq, Eq, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct HallwayCell {
    pub owner: usize,
    pub step: usize,
    pub is_goal: bool,
    /// Column in the board grid: L + step − 1, right after the track.
    pub column: usize,
}

/// Where a piece can stand.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Position {
    Track { index: usize },
    Hallway { owner: usize, step: usize },
}
