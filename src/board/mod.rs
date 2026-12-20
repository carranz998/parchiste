//! The board model: track ring, hallways, players and the path helpers.
//!
//! Every row of the track has the same columns, so the board stores only the
//! per-row facts (safe columns, start column) and the players. Track squares
//! and hallway cells are derived on demand instead of being kept as N × L
//! records: memory stays O(N + L) however long the rows are.

mod builder;
mod model;
mod navigation;
mod svg;

#[cfg(test)]
mod tests;

use serde::Serialize;

pub use model::{HallwayCell, Player, Position, TrackSquare};
pub use svg::CELL_SIZE;

/// A built, validated board. Every field is derived from a [`Config`](crate::Config).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    player_count: usize,
    track_length: usize,
    hallway_length: usize,
    goal_is_cell: bool,
    steps_to_goal: usize,
    safe_offsets: Vec<usize>,
    start_offset: usize,
    players: Vec<Player>,
}

impl Board {
    pub fn player_count(&self) -> usize {
        self.player_count
    }

    /// L: track squares per row.
    pub fn track_length(&self) -> usize {
        self.track_length
    }

    /// H: hallway squares per player.
    pub fn hallway_length(&self) -> usize {
        self.hallway_length
    }

    pub fn goal_is_cell(&self) -> bool {
        self.goal_is_cell
    }

    /// G: steps from the entry to the goal (H + 1 with a goal cell, else H).
    pub fn steps_to_goal(&self) -> usize {
        self.steps_to_goal
    }

    /// Columns of the safe squares, the same on every row, ascending.
    pub fn safe_offsets(&self) -> &[usize] {
        &self.safe_offsets
    }

    pub fn start_offset(&self) -> usize {
        self.start_offset
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    /// The track square at `index`, or `None` past the end of the track.
    pub fn track_square(&self, index: usize) -> Option<TrackSquare> {
        if index >= self.total_track_squares() {
            return None;
        }
        let l = self.track_length;
        let (row, column) = (index / l, index % l);
        Some(TrackSquare {
            index,
            row,
            column,
            safe: self.is_safe_column(column),
            start_of: (column == self.start_offset).then_some(row),
            entry_of: (column == l - 1).then_some(row),
        })
    }

    /// Every track square in index order, computed as it is read.
    pub fn track(&self) -> impl Iterator<Item = TrackSquare> + '_ {
        (0..self.total_track_squares()).filter_map(|i| self.track_square(i))
    }

    /// The hallway of one player, ending in the goal. Empty for an unknown player.
    pub fn hallway(&self, player: usize) -> Vec<HallwayCell> {
        if player >= self.player_count {
            return Vec::new();
        }
        let g = self.steps_to_goal;
        (1..=g)
            .map(|step| HallwayCell {
                owner: player,
                step,
                is_goal: step == g,
            })
            .collect()
    }

    /// T = N × L.
    pub fn total_track_squares(&self) -> usize {
        self.player_count * self.track_length
    }

    pub fn safe_square_count(&self) -> usize {
        self.player_count * self.safe_offsets.len()
    }

    fn is_safe_column(&self, column: usize) -> bool {
        self.safe_offsets.binary_search(&column).is_ok()
    }
}
