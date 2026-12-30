//! Turns a match into what the apps show.
//!
//! The drawing of the board, in [`svg`], never changes. What does change is a
//! [`GameView`]: where the pawns are, how they got there and what the player can
//! do. This module changes nothing in a match, but for taking the walks it has
//! shown.

mod abilities;
mod action_ids;
mod actions;
mod draft;
mod info;
mod layout;
mod moves;
mod records;
mod squares;
pub mod svg;

use crate::board::Board;
use crate::rules::{Match, Stage, SPAWN_ROLL};

pub use abilities::{abilities_of, tag_groups};
#[cfg(test)]
pub use action_ids::action_id;
pub use action_ids::{action_of, answer_of};
pub use info::info_of;
#[cfg(test)]
pub use moves::{FLIGHT_MS, MAX_HOPS};
pub use records::*;

use actions::actions_of;
use draft::draft_of;
use layout::places;
use moves::moves_of;
use squares::{squares_of, target_of, tokens_of};

/// Time between a turn starting and its roll, in milliseconds: enough to read
/// what happened in the last one. Automatic players take it for each thing they do.
const ROLL_DELAY_MS: u32 = 1000;

/// The same after a duel, which has more to read.
pub const DUEL_DELAY_MS: u32 = 3500;

/// The view of a match, with the moves since the last one.
pub fn view_of(state: &mut Match, dice_sides: u32) -> GameView {
    let moves = moves_of(state);
    let places = places(&state.board, &state.pawns);
    let mut pawns = Vec::with_capacity(places.len());
    let asked: Option<Vec<_>> = state
        .asking()
        .map(|ask| ask.choices.iter().filter_map(|c| c.pawn).collect());
    let to_act = state.to_act();
    let by_hand = !state.is_automatic(to_act);
    for (i, (point, radius)) in places.into_iter().enumerate() {
        let (player, pawn) = (i / state.pawn_count(), i % state.pawn_count());
        let on_turn = player == state.turn;
        let color = Board::player_color(player);
        let on_board = state.pawns[player][pawn];
        pawns.push(PawnView {
            id: i as u32,
            x: point.x,
            y: point.y,
            radius,
            color: color.into(),
            number: state.number(player, pawn) as u32,
            number_color: readable_on(color).into(),
            points: on_board.points,
            has_key: on_board.has_key,
            movable: match &asked {
                Some(asked) => asked.contains(&(player, pawn)),
                None => on_turn && by_hand && !state.options_of(pawn).is_empty(),
            },
            selectable: match &asked {
                Some(asked) => asked.contains(&(player, pawn)),
                None => on_turn && by_hand && state.is_selectable(pawn),
            },
            selected: asked.is_none() && on_turn && state.selected == Some(pawn),
            abilities: {
                let kit = state.kit((player, pawn)).iter();
                kit.map(|ability| ability.name.to_string()).collect()
            },
        });
    }
    let can_ever_spawn = dice_sides >= SPAWN_ROLL;
    let goes_on = can_ever_spawn
        && state.asking().is_none()
        && match state.stage {
            Stage::Draft | Stage::Over => false,
            _ if !by_hand => true,
            stage => stage == Stage::Roll && !state.may_wait(),
        };
    let (shown, roll) = state.shown_resting(goes_on);
    let (mover, moving_roll) = state.shown_moving();
    GameView {
        pawns,
        moves,
        actions: if by_hand {
            actions_of(state)
        } else {
            Vec::new()
        },
        target: target_of(state),
        tokens: tokens_of(state),
        squares: squares_of(state),
        draft: draft_of(state),
        turn_color: Board::player_color(shown).into(),
        roll,
        moving_color: Board::player_color(mover).into(),
        moving_roll,
        goes_on,
        delay_ms: if state.dueled {
            DUEL_DELAY_MS
        } else {
            ROLL_DELAY_MS
        },
        message: if can_ever_spawn {
            state.message()
        } else {
            format!("No {SPAWN_ROLL} on this dice: no pawn can come out")
        },
    }
}

/// Near-black or white, whichever is easier to read on a colour, by how bright
/// the eye sees it.
fn readable_on(color: &str) -> &'static str {
    let rgb = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0);
    let (r, g, b) = (rgb >> 16 & 0xff, rgb >> 8 & 0xff, rgb & 0xff);
    if r * 299 + g * 587 + b * 114 > 150_000 {
        "#212121"
    } else {
        "#ffffff"
    }
}

#[cfg(test)]
mod tests {
    use super::readable_on;

    #[test]
    fn numbers_are_dark_on_light_colors_and_white_on_dark_ones() {
        assert_eq!(readable_on("#fdd835"), "#212121");
        assert_eq!(readable_on("#8e24aa"), "#ffffff");
    }
}
