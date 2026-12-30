//! How the pawns got to where they are, to animate them.

use crate::rules::Match;

use super::layout::{places, point_at};
use super::records::PawnMove;

/// Time a pawn takes to hop to the next square, in milliseconds.
const HOP_MS: usize = 180;

/// Time a pawn takes to come out of home or go back to it, in milliseconds.
pub const FLIGHT_MS: usize = 500;

/// The most hops shown for one move. A longer move, from a dice with many
/// sides, is shown as this many longer hops, so it is never slow to watch.
pub const MAX_HOPS: usize = 15;

/// Takes what moved since the last view, as moves one after another, each from
/// where its pawn was drawn to where it is drawn next.
pub fn moves_of(state: &mut Match) -> Vec<PawnMove> {
    let mut delay_ms = 0;
    let walks = state.take_walks();
    let board = &state.board;
    let to_move = |walk: crate::rules::Walk| {
        let id = walk.player * board.pawn_count() + walk.pawn;
        let mut path = vec![places(board, &walk.before)[id].0];
        let steps = walk.path.len();
        let hops = steps.min(MAX_HOPS);
        path.extend((1..hops).filter_map(|hop| {
            let progress = walk.path[steps * hop / hops - 1];
            let (column, row) = board.cell_at(walk.player, progress)?;
            Some(point_at(board, column as f32 + 0.5, row as f32 + 0.5))
        }));
        path.push(places(board, &walk.after)[id].0);
        let hop_ms = if steps == 0 { FLIGHT_MS } else { HOP_MS };
        let duration_ms = ((path.len() - 1) * hop_ms) as u32;
        let started = delay_ms;
        delay_ms += duration_ms;
        PawnMove {
            id: id as u32,
            delay_ms: started,
            path,
            duration_ms,
        }
    };
    walks.into_iter().map(to_move).collect()
}
