//! Parchís board for N players.
//!
//! The board is N identical rows joined into one ring of `N × L` track squares.
//! Each row ends at its owner's entry square, which runs straight into that
//! player's hallway and goal. This crate builds that model from the structure
//! parameters and validates it.
//!
//! The Android app sends a fully specified [`Config`] as JSON to
//! [`render_board_svg`], which parses it, builds the board and returns it drawn
//! as an SVG document for the app to show.

uniffi::setup_scaffolding!();

mod board;
mod config;
mod error;
mod ffi;

pub use board::{Board, HallwayCell, Player, Position, TrackSquare, CELL_SIZE};
pub use config::{
    BoardConfig, Config, Constraints, PlayerConfig, MAX_HALLWAY_LENGTH, MAX_PLAYER_COUNT,
    MAX_TRACK_LENGTH,
};
pub use error::{describe_build_errors, BoardError};
pub use ffi::{render_board_svg, BoardSvg, ParchisteError};
