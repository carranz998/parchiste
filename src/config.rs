//! The board parameters the app sends, their defaults, and the design rules
//! every board must follow.

/// Largest board the library builds, whatever the rules allow. These keep the
/// board, and the SVG drawn from it, small enough for a phone.
pub const MAX_PLAYER_COUNT: usize = 100;
/// Largest L, track squares per row.
pub const MAX_TRACK_LENGTH: usize = 10_000;
/// Largest H, hallway squares per player.
pub const MAX_HALLWAY_LENGTH: usize = 1_000;

/// Most pawns per team: enough for a long match, and few enough for all their
/// abilities to be different.
pub const MAX_PAWN_COUNT: usize = 8;

/// The structure parameters of a board, as the app edits them. Built from
/// [`BoardConfig::default`], the one place the default board is defined.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record, serde::Serialize, serde::Deserialize)]
pub struct BoardConfig {
    /// N: number of rows, one per player.
    pub player_count: u32,
    /// Pawns of each player, from 1 to [`MAX_PAWN_COUNT`]. A home has a square
    /// for each.
    pub pawn_count: u32,
    /// L: track squares per row. Total track is N × L.
    pub track_length: u32,
    /// H: squares between the entry and the goal.
    pub hallway_length: u32,
    /// true: the goal is an extra cell after the hallway, reached on step H + 1.
    /// false: the last hallway square is the goal.
    pub goal_is_cell: bool,
    /// Gaps between consecutive safe squares, listed moving away from the goal.
    pub safe_gap_pattern: Vec<u32>,
    /// D₀: distance to the goal of the first safe square.
    pub safe_anchor_distance: u32,
    /// Square where a new piece comes in. `None` means L − 1, the entry.
    pub start_offset: Option<u32>,
}

impl Default for BoardConfig {
    fn default() -> Self {
        Self {
            player_count: 6,
            pawn_count: 4,
            track_length: 17,
            hallway_length: 9,
            goal_is_cell: true,
            safe_gap_pattern: vec![5, 5, 7],
            safe_anchor_distance: 10,
            start_offset: None,
        }
    }
}

/// The design rules, checked before the board is built. The app never sees
/// them: they are fixed by [`Constraints::design_rules`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constraints {
    pub min_players: usize,
    pub max_players: usize,
    /// Every gap between consecutive safe squares, row breaks included.
    pub allowed_safe_gaps: Vec<usize>,
    /// Distances to the goal that must land on a safe square.
    pub required_safe_distances: Vec<usize>,
    /// true rejects boards whose start square is not safe.
    pub start_must_be_safe: bool,
}

impl Constraints {
    /// The rules every board the app asks for must follow.
    pub fn design_rules() -> Self {
        Self {
            min_players: 2,
            max_players: 15,
            allowed_safe_gaps: vec![5, 7],
            required_safe_distances: vec![10, 20],
            start_must_be_safe: false,
        }
    }
}
