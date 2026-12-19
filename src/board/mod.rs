//! The board model: track ring, hallways, players and the path helpers.

mod builder;
mod model;
mod navigation;

#[cfg(test)]
mod tests;

use serde::Serialize;

pub use model::{HallwayCell, Player, Position, TrackSquare};

/// A built, validated board. Every field is derived from a [`Config`].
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
    track: Vec<TrackSquare>,
    hallways: Vec<Vec<HallwayCell>>,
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

    pub fn track(&self) -> &[TrackSquare] {
        &self.track
    }

    /// The hallway of one player, ending in the goal. Empty for an unknown player.
    pub fn hallway(&self, player: usize) -> &[HallwayCell] {
        self.hallways.get(player).map_or(&[], Vec::as_slice)
    }

    /// T = N × L.
    pub fn total_track_squares(&self) -> usize {
        self.track.len()
    }

    pub fn safe_square_count(&self) -> usize {
        self.player_count * self.safe_offsets.len()
    }

    /// (rows, columns) of the board grid: N × (L + G).
    pub fn grid_size(&self) -> (usize, usize) {
        (self.player_count, self.track_length + self.steps_to_goal)
    }
}
