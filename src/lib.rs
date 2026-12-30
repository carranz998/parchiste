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

uniffi::setup_scaffolding!();

// They depend on each other one way: `api` → `view`, `save` and `auto` → `rules` → `board`,
// and any of them on `config` and `error`.
mod api;
mod auto;
mod board;
mod config;
mod error;
mod rules;
mod save;
mod view;

pub use api::{
    all_tags, default_board_config, default_dice_sides, player_colors, render_board_svg, roll_dice,
    search_abilities, BoardSvg, Game, ParchisteError,
};
pub use config::BoardConfig;
pub use rules::tags::{TagFilter, TagMatch};
pub use view::{
    AbilityInfo, ActionView, DraftPawn, DraftView, GameView, PathPoint, PawnMove, PawnView,
    SquareView, TagGroup, TargetView, TokenView,
};
