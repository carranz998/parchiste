//! Where the pawns and the squares are in the drawing of the board.

use crate::board::Board;
use crate::rules::Pawns;

use super::records::PathPoint;
use super::svg::{CELL_SIZE, MARGIN};

/// Centre and radius of every pawn, by [`PawnView::id`](super::records::PawnView::id).
pub fn places(board: &Board, pawns: &Pawns) -> Vec<(PathPoint, f32)> {
    // Every pawn: its owner, its number and its square, if not at home.
    let mut placed = Vec::new();
    for (player, team) in pawns.iter().enumerate() {
        for (pawn, on_board) in team.iter().enumerate() {
            let cell = on_board.progress.and_then(|p| board.cell_at(player, p));
            placed.push((player, pawn, cell));
        }
    }
    let numbered = placed.iter().enumerate();
    let places = numbered.map(|(i, &(player, pawn, cell))| {
        let (point, radius) = if let Some((column, row)) = cell {
            let sharing = placed.iter().filter(|p| p.2 == cell).count();
            let slot = placed[..i].iter().filter(|p| p.2 == cell).count();
            let (dx, dy, radius) = place_in_cell(slot, sharing);
            (point_at(board, column as f32 + dx, row as f32 + dy), radius)
        } else {
            // Home is left of the track, with a place for each pawn.
            let (dx, dy, radius) = place_in_cell(0, 1);
            let column = pawn as f32 - board.home_length() as f32;
            (point_at(board, column + dx, player as f32 + dy), radius)
        };
        (point, radius * CELL_SIZE as f32)
    });
    places.collect()
}

/// The point of the drawing at a column and row, in squares from the top-left
/// corner of the track. The columns of the homes are negative.
pub fn point_at(board: &Board, column: f32, row: f32) -> PathPoint {
    let (side, margin) = (CELL_SIZE as f32, MARGIN as f32);
    PathPoint {
        x: margin + (board.home_length() as f32 + column) * side,
        y: margin + row * side,
    }
}

/// Centre and radius of a pawn that shares its square with others, as
/// fractions of the square's side: alone in the middle, or in the smallest
/// grid that holds them all, filled row by row.
fn place_in_cell(slot: usize, sharing: usize) -> (f32, f32, f32) {
    if sharing <= 1 {
        return (0.5, 0.5, 0.36);
    }
    let columns = (1..).find(|c| c * c >= sharing).unwrap_or(sharing);
    let rows = sharing.div_ceil(columns);
    let step = 1.0 / columns as f32;
    let (column, row) = ((slot % columns) as f32, (slot / columns) as f32);
    (
        (column + 0.5) * step,
        0.5 + (row + 0.5 - rows as f32 / 2.0) * step,
        0.4 * step,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pawns_sharing_a_square_stay_inside_it_and_do_not_overlap() {
        for sharing in 1..=60 {
            let spots: Vec<_> = (0..sharing).map(|i| place_in_cell(i, sharing)).collect();
            for (i, a) in spots.iter().enumerate() {
                for v in [a.0, a.1] {
                    assert!(v - a.2 >= 0.0 && v + a.2 <= 1.0, "{sharing} pawns");
                }
                for b in &spots[..i] {
                    assert!((a.0 - b.0).hypot(a.1 - b.1) >= a.2 + b.2, "{sharing} pawns");
                }
            }
        }
    }
}
