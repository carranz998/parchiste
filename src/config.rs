//! Structure parameters and constraint parameters, as stored in a board config.

use serde::{Deserialize, Serialize};

/// A whole config file: the board's structure plus the rules it must satisfy.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub board: BoardConfig,
    #[serde(default)]
    pub constraints: Constraints,
}

/// The structure parameters.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoardConfig {
    /// N: number of rows, one per player.
    pub player_count: usize,
    /// L: track squares per row. Total track is N × L.
    pub track_length: usize,
    /// H: squares between the entry and the goal.
    pub hallway_length: usize,
    /// true: the goal is an extra cell after the hallway, reached on step H + 1.
    /// false: the last hallway square is the goal.
    #[serde(default = "yes")]
    pub goal_is_cell: bool,
    /// Gaps between consecutive safe squares, listed moving away from the goal.
    pub safe_gap_pattern: Vec<usize>,
    /// D₀: distance to the goal of the first safe square.
    pub safe_anchor_distance: usize,
    /// Square where a new piece comes in. `None` means L − 1, the entry.
    #[serde(default)]
    pub start_offset: Option<usize>,
    /// Row order and label of each row. When empty, default players are used.
    #[serde(default)]
    pub players: Vec<PlayerConfig>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PlayerConfig {
    pub id: String,
    pub name: String,
}

/// The design rules, checked before the board is built.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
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

impl Default for Constraints {
    fn default() -> Self {
        Self {
            min_players: 2,
            max_players: 15,
            allowed_safe_gaps: vec![5, 7],
            required_safe_distances: vec![10, 20],
            start_must_be_safe: false,
        }
    }
}

impl Default for BoardConfig {
    /// The current board with 4 players.
    fn default() -> Self {
        Self {
            player_count: 4,
            track_length: 17,
            hallway_length: 7,
            goal_is_cell: true,
            safe_gap_pattern: vec![5, 5, 7],
            safe_anchor_distance: 10,
            start_offset: None,
            players: default_players(4),
        }
    }
}

impl Config {
    /// Reads a config from JSON text.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// The "safe start" preset: a 9-square hallway makes the start square safe.
    pub fn safe_start() -> Self {
        let mut config = Self::default();
        config.board.hallway_length = 9;
        config.constraints.start_must_be_safe = true;
        config
    }
}

/// Creates `n` default players.
pub fn default_players(n: usize) -> Vec<PlayerConfig> {
    (0..n.min(15))
        .enumerate()
        .map(|(i, _)| PlayerConfig {
            id: format!("p{}", i + 1),
            name: format!("Player {}", i + 1),
        })
        .collect()
}
