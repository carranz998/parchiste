//! What the apps can call, through UniFFI: every exported function and object.
//!
//! It only puts the other modules together: the rules are in [`crate::rules`],
//! and what the apps show in [`crate::view`].

mod abilities;
mod board;
mod dice;
mod error;
mod game;

pub use abilities::{all_tags, search_abilities};
pub use board::{default_board_config, player_colors, render_board_svg, BoardSvg};
pub use dice::{default_dice_sides, roll_dice};
pub use error::ParchisteError;
pub use game::Game;
