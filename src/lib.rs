//! Parchís board for N players.
//!
//! The board is N identical rows joined into one ring of `N × L` track squares.
//! Each row ends at its owner's entry square, which runs straight into that
//! player's hallway and goal.
//!
//! The Android app starts from [`default_board_config`], edits those
//! parameters and passes them to [`render_board_svg`], which checks them
//! against the design rules, builds the board and returns it drawn as an SVG
//! document. The app draws that document once and
//! shows it as is: the board never changes after it is built.
//!
//! [`protocol`] runs a game between peers with no trusted machine: each
//! player keeps the full state, peers exchange signed moves and dice
//! contributions, and every peer checks every move.

uniffi::setup_scaffolding!();

mod board;
mod config;
mod error;
mod ffi;
pub mod protocol;

pub use config::BoardConfig;
pub use ffi::{default_board_config, render_board_svg, BoardSvg, ParchisteError};
