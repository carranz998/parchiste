//! Parchís board for N players.
//!
//! The board is N identical rows joined into one ring of `N × L` track squares.
//! Each row ends at its owner's entry square, which runs straight into that
//! player's hallway and goal.
//!
//! The Android app starts from [`default_board_config`], edits those
//! parameters and passes them to [`render_board_svg`], which checks them
//! against the design rules, builds the board and returns it drawn as an SVG
//! document. The board never changes after it is built, so the app can cache
//! that drawing. The pawns do change: [`Game`] holds them, rolls the dice and
//! returns where to draw them on top.
//!
//! [`protocol`] runs a game between peers with no trusted machine: each
//! player keeps the full state, peers exchange signed moves and dice
//! contributions, and every peer checks every move.

uniffi::setup_scaffolding!();

mod board;
mod config;
mod dice;
mod error;
mod ffi;
mod game;
pub mod protocol;
mod rules;

pub use config::BoardConfig;
pub use dice::{default_dice_sides, roll_dice};
pub use ffi::{default_board_config, player_colors, render_board_svg, BoardSvg, ParchisteError};
pub use game::{
    all_abilities, all_tags, search_abilities, AbilityInfo, ActionView, DraftPawn, DraftView, Game,
    GameView, PathPoint, PawnMove, PawnView, SquareView, TagGroup, TargetView, TokenView,
};
pub use rules::tags::{TagFilter, TagMatch};
