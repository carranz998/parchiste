//! UniFFI exports: build a board from its JSON config and hand it over as
//! records ([`Board`] and its squares), so bindings need no model of their own.

use std::fmt;

use crate::error::describe_build_errors;
use crate::{Board, Config};

// UniFFI has no `usize`. Board values are small counts and indexes, so they
// cross as a signed 32-bit integer: `Int` in Kotlin, ready for indexing.
uniffi::custom_type!(usize, i32, {
    remote,
    lower: |n| i32::try_from(n).expect("board values fit in an i32"),
    try_lift: |n| Ok(usize::try_from(n)?),
});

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

/// Parses the JSON config and builds the board.
#[uniffi::export]
pub fn build_board(config_json: String) -> Result<Board, ParchisteError> {
    let config =
        Config::from_json(&config_json).map_err(|e| ParchisteError::Config(e.to_string()))?;
    Board::build(&config).map_err(|errors| ParchisteError::Build(describe_build_errors(&errors)))
}
