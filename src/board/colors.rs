//! The colours of the players, which with a number tell every pawn apart.

use super::Board;

/// Colours of the players, by row: red, blue, green, yellow, purple, orange,
/// then the rest, repeating past 15 players.
const PALETTE: [&str; 15] = [
    "#e53935", "#1e88e5", "#43a047", "#fdd835", "#8e24aa", "#fb8c00", "#00acc1", "#d81b60",
    "#7cb342", "#3949ab", "#ff7043", "#26a69a", "#c0ca33", "#5c6bc0", "#ec407a",
];

impl Board {
    /// The colour of a player's row and pawns, as #rrggbb.
    pub fn player_color(player: usize) -> &'static str {
        PALETTE[player % PALETTE.len()]
    }

    /// How many players before this one have the same colour.
    pub fn same_color_before(player: usize) -> usize {
        player / PALETTE.len()
    }
}
