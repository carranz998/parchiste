//! The board: what its SVG drawing and the pawns' path need, built once from a validated config.
//!
//! Every row of the track has the same columns, so the board stores only the
//! per-row facts (safe columns, start column): memory stays O(N + L) however
//! long the rows are.

mod builder;
mod path;
mod svg;

#[cfg(test)]
mod tests;

pub use svg::{CELL_SIZE, MARGIN};

/// A built, validated board, derived from a [`BoardConfig`](crate::config::BoardConfig).
#[derive(Clone, Debug, Default)]
pub struct Board {
    player_count: usize,
    /// Pawns of each player.
    pawn_count: usize,
    track_length: usize,
    /// G: steps from the entry to the goal (H + 1 with a goal cell, else H).
    steps_to_goal: usize,
    /// Columns of the safe squares, the same on every row, ascending.
    safe_offsets: Vec<usize>,
    start_offset: usize,
}
