//! What is drawn on the squares: the markers, those to choose from, and where
//! the selected pawn would land.

use crate::board::Board;
use crate::rules::Match;

use super::action_ids::answer_id;
use super::layout::point_at;
use super::records::{SquareView, TargetView, TokenView};
use super::svg::CELL_SIZE;

/// The markers on the board.
pub fn tokens_of(state: &Match) -> Vec<TokenView> {
    let view = |token: &crate::rules::Token| {
        let (column, row) = state.board.track_square(token.cell);
        let center = point_at(&state.board, column as f32 + 0.5, row as f32 + 0.5);
        TokenView {
            x: center.x,
            y: center.y,
            size: CELL_SIZE as f32,
            color: Board::player_color(token.by.0).into(),
            label: token.name().into(),
        }
    };
    state.tokens.iter().map(view).collect()
}

/// The squares a question is about.
pub fn squares_of(state: &Match) -> Vec<SquareView> {
    let choices = state.asking().map_or(&[][..], |ask| &ask.choices);
    let numbered = choices.iter().enumerate();
    let view = |(i, choice): (usize, &crate::rules::Choice)| {
        let (column, row) = state.board.track_square(choice.cell?);
        let corner = point_at(&state.board, column as f32, row as f32);
        Some(SquareView {
            id: answer_id(i),
            x: corner.x,
            y: corner.y,
            size: CELL_SIZE as f32,
        })
    };
    numbered.filter_map(view).collect()
}

/// Where the pending roll or bonus takes the selected pawn.
pub fn target_of(state: &Match) -> Option<TargetView> {
    let progress = state.destination(state.selected?)?;
    let (column, row) = state.board.cell_at(state.turn, progress)?;
    let corner = point_at(&state.board, column as f32, row as f32);
    Some(TargetView {
        x: corner.x,
        y: corner.y,
        size: CELL_SIZE as f32,
        color: Board::player_color(state.turn).into(),
    })
}
