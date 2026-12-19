//! UniFFI exports: a single string-in / string-out function.

use std::fmt;

use crate::error::describe_build_errors;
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

/// Parses the JSON config and returns the full board as JSON.
#[uniffi::export]
pub fn build_board_json(config_json: String) -> Result<String, ParchisteError> {
    let config =
        Config::from_json(&config_json).map_err(|e| ParchisteError::Config(e.to_string()))?;
    let board = Board::build(&config)
        .map_err(|errors| ParchisteError::Build(describe_build_errors(&errors)))?;
    serde_json::to_string(&board).map_err(|e| ParchisteError::Build(e.to_string()))
}
