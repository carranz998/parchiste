//! UniFFI exports: a single string-in / string-out function.

use std::fmt;

use crate::{Board, Config};

#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum ParchisteError {
    Config(String),
    Build(String),
}

impl fmt::Display for ParchisteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(msg) | Self::Build(msg) => f.write_str(msg),
        }
    }
}

/// Parses the JSON config and returns the board summary text.
#[uniffi::export]
pub fn build_board_summary(config_json: String) -> Result<String, ParchisteError> {
    let config =
        Config::from_json(&config_json).map_err(|e| ParchisteError::Config(e.to_string()))?;
    let board = Board::build(&config).map_err(|errors| {
        let lines: Vec<String> = errors.iter().map(|e| format!("  - {e}")).collect();
        ParchisteError::Build(format!("The board can't be built:\n{}", lines.join("\n")))
    })?;
    Ok(board.summary())
}

/// Parses the JSON config and returns the full board as JSON.
#[uniffi::export]
pub fn build_board_json(config_json: String) -> Result<String, ParchisteError> {
    let config =
        Config::from_json(&config_json).map_err(|e| ParchisteError::Config(e.to_string()))?;
    let board = Board::build(&config).map_err(|errors| {
        let lines: Vec<String> = errors.iter().map(|e| format!("  - {e}")).collect();
        ParchisteError::Build(format!("The board can't be built:\n{}", lines.join("\n")))
    })?;
    serde_json::to_string(&board).map_err(|e| ParchisteError::Build(e.to_string()))
}
