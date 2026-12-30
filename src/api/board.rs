//! The default board parameters, and a board built from parameters and handed
//! over as an SVG document, so bindings need no model of the board and nothing
//! of size N × L crosses the boundary.

use crate::board::Board;
use crate::config::{BoardConfig, Constraints};
use crate::error::describe_build_errors;
use crate::view::svg::{self, CELL_SIZE};

use super::error::ParchisteError;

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
    let (width, height) = svg::size(&board);
    Ok(BoardSvg {
        svg: svg::draw(&board, dark),
        width: width as f32,
        height: height as f32,
        cell_size: CELL_SIZE as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_board_svg_reports_rule_breaks_as_errors() {
        let out = render_board_svg(default_board_config(), false).unwrap();
        // Default: a home of 4, L = 17, G = 10, N = 6.
        assert_eq!((out.width, out.height), (622.0, 122.0));

        let mut c = default_board_config();
        c.track_length = 1_000_000;
        let Err(ParchisteError::Build(message)) = render_board_svg(c, false) else {
            panic!("an oversized board should be rejected");
        };
        assert!(message.contains("trackLength is 1000000"), "{message}");
    }
}
