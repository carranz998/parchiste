//! The board model: track ring, hallways, players and the path helpers.

mod builder;
mod model;
mod navigation;

#[cfg(test)]
mod tests;

use serde::Serialize;

pub use model::{HallwayCell, Player, Position, TrackSquare};

/// A built, validated board. Every field is derived from a [`Config`].
#[derive(Clone, Debug, Serialize, uniffi::Record)]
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

    /// Formats a human-readable summary of the board.
    pub fn summary(&self) -> String {
        use std::fmt::Write;

        let mut out = String::new();
        let (l, g) = (self.track_length(), self.steps_to_goal());
        let (rows, cols) = self.grid_size();
        let hallway = if self.goal_is_cell() {
            format!("hallway {} + goal", self.hallway_length())
        } else {
            format!(
                "hallway {}, the last square is the goal",
                self.hallway_length()
            )
        };
        let offsets: Vec<String> = self.safe_offsets().iter().map(usize::to_string).collect();
        let to_go: Vec<String> = self
            .safe_offsets()
            .iter()
            .map(|o| (g + l - 1 - o).to_string())
            .collect();
        let start = self.start_offset();

        writeln!(
            out,
            "Board: {} players, {} track squares ({l} per row), {} safe",
            self.player_count(),
            self.total_track_squares(),
            self.safe_square_count()
        )
        .unwrap();
        writeln!(
            out,
            "Grid: {rows} rows \u{00d7} {cols} columns (track {l} + {hallway})"
        )
        .unwrap();
        writeln!(out, "Entry to goal: {g} steps").unwrap();
        writeln!(
            out,
            "Safe squares per row: {} ({} to go)",
            offsets.join(", "),
            to_go.join(", ")
        )
        .unwrap();
        writeln!(
            out,
            "Start: square {start} of each row{}; {}",
            if start == l - 1 { " (the entry)" } else { "" },
            if self.safe_offsets().contains(&start) {
                "safe"
            } else {
                "not safe"
            }
        )
        .unwrap();
        writeln!(out, "Trip from start to goal: {} steps", self.trip_length()).unwrap();
        writeln!(out).unwrap();
        writeln!(
            out,
            "{:>3}  {:<8}  {:>5}  {:>5}",
            "Row", "Player", "Start", "Entry"
        )
        .unwrap();
        for p in self.players() {
            writeln!(
                out,
                "{:>3}  {:<8}  {:>5}  {:>5}",
                p.index + 1,
                p.name,
                p.start,
                p.entry
            )
            .unwrap();
        }
        out
    }
}
