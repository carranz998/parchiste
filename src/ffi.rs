//! UniFFI exports: build a board from its JSON config and hand it over as an
//! SVG document, so bindings need no model of the board and nothing of size
//! N × L crosses the boundary.

use std::fmt;

use crate::error::describe_build_errors;
use crate::{Board, Config, CELL_SIZE};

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

/// A board drawn as SVG, with its size in SVG user units.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BoardSvg {
    pub svg: String,
    pub width: f32,
    pub height: f32,
    /// Side of one square, in the same units.
    pub cell_size: f32,
}

/// Parses the JSON config, builds the board and draws it as SVG.
#[uniffi::export]
pub fn render_board_svg(config_json: String) -> Result<BoardSvg, ParchisteError> {
    let config =
        Config::from_json(&config_json).map_err(|e| ParchisteError::Config(e.to_string()))?;
    let board = Board::build(&config)
        .map_err(|errors| ParchisteError::Build(describe_build_errors(&errors)))?;
    let (width, height) = board.svg_size();
    Ok(BoardSvg {
        svg: board.to_svg(),
        width: width as f32,
        height: height as f32,
        cell_size: CELL_SIZE as f32,
    })
}
