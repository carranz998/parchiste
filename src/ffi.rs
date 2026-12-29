//! UniFFI exports: the default board parameters, and a board built from
//! parameters and handed over as an SVG document, so bindings need no model of
//! the board and nothing of size N × L crosses the boundary.

use std::fmt;

use crate::board::{Board, CELL_SIZE};
use crate::config::{BoardConfig, Constraints};
use crate::error::describe_build_errors;

#[derive(Debug, PartialEq, Eq, uniffi::Error)]
#[uniffi(flat_error)]
pub enum ParchisteError {
    /// The parameters break a design rule; the message lists every reason.
    Build(String),
    /// The saved match cannot be read.
    Save(String),
}

impl fmt::Display for ParchisteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Build(msg) | Self::Save(msg) => f.write_str(msg),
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

/// The parameters of the default board, for the app to start from.
#[uniffi::export]
pub fn default_board_config() -> BoardConfig {
    BoardConfig::default()
}

/// The colours of the first `count` players, as #rrggbb, to choose who plays
/// before there is a board. No more than a board can have.
#[uniffi::export]
pub fn player_colors(count: u32) -> Vec<String> {
    let count = Constraints::design_rules().max_players.min(count as usize);
    (0..count).map(|p| Board::player_color(p).into()).collect()
}

/// Checks the parameters against the design rules, builds the board and
/// draws it as SVG, with colours for a black background if `dark`.
#[uniffi::export(default(dark = false))]
pub fn render_board_svg(config: BoardConfig, dark: bool) -> Result<BoardSvg, ParchisteError> {
    let board = Board::build(&config)
        .map_err(|errors| ParchisteError::Build(describe_build_errors(&errors)))?;
    let (width, height) = board.svg_size();
    Ok(BoardSvg {
        svg: board.to_svg(dark),
        width: width as f32,
        height: height as f32,
        cell_size: CELL_SIZE as f32,
    })
}
