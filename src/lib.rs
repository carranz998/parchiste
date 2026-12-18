//! Parchís board for N players.
//!
//! The board is N identical rows joined into one ring of `N × L` track squares.
//! Each row ends at its owner's entry square, which runs straight into that
//! player's hallway and goal. This crate builds that model from the structure
//! parameters and validates it.
//!
//! ```
//! use parchis_board::{Board, Config};
//!
//! let board = Board::build(&Config::default()).unwrap();
//! assert_eq!(board.total_track_squares(), 68);
//! assert_eq!(board.safe_offsets(), &[4, 9, 14]);
//! ```

mod board;
mod config;
mod error;

pub use board::{Board, HallwayCell, Player, Position, TrackSquare};
pub use config::{default_players, BoardConfig, Config, Constraints, PlayerConfig};
pub use error::BoardError;
