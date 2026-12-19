//! Parchís board for N players.
//!
//! The board is N identical rows joined into one ring of `N × L` track squares.
//! Each row ends at its owner's entry square, which runs straight into that
//! player's hallway and goal. This crate builds that model from the structure
//! parameters and validates it.
//!
//! Load a fully specified [`Config`] from JSON and build the board.

uniffi::setup_scaffolding!();

mod board;
mod config;
mod error;
mod ffi;

pub use board::{Board, HallwayCell, Player, Position, TrackSquare};
pub use config::{BoardConfig, Config, Constraints, PlayerConfig};
pub use error::{describe_build_errors, BoardError};
pub use ffi::build_board_json;
