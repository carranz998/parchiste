//! Draws a board as an SVG document.
//!
//! The drawing grows with N + L + G, not with N × L squares:
//!
//! - Every row has the same safe columns, so the track is one background
//!   rectangle, one rectangle per run of adjacent safe columns spanning all
//!   rows, and a grid of lines instead of a rectangle per square.
//! - The grid is split into tiles of [`TILE`] × [`TILE`] squares, so a viewer
//!   zoomed into one part of the board skips the paths it cannot see.
//! - The safe-column outline and the hallway grid are defined once in `<defs>`
//!   and placed with `<use>`, which takes its colour from the placement.
//! - Coordinates are whole numbers wherever possible, which keeps the text
//!   short and avoids float formatting.

use std::fmt::Write;

use crate::board::Board;

/// Side of one square, in SVG user units (pixels at scale 1).
pub const CELL_SIZE: usize = 20;
/// Squares per side of one grid tile.
const TILE: usize = 64;
/// Space around the board so its outer lines are not cut in half.
pub const MARGIN: usize = 1;

/// Colours of the track. The players' are the same on every background.
struct TrackColors {
    regular_fill: &'static str,
    regular_border: &'static str,
    safe_fill: &'static str,
    safe_border: &'static str,
}

/// For a white background.
const LIGHT: TrackColors = TrackColors {
    regular_fill: "#eeeeee",
    regular_border: "#bdbdbd",
    safe_fill: "#c8e6c9",
    safe_border: "#66bb6a",
};

/// For a black background.
const DARK: TrackColors = TrackColors {
    regular_fill: "#1e1e1e",
    regular_border: "#4a4a4a",
    safe_fill: "#1b3d1f",
    safe_border: "#4c9a50",
};

const HALLWAY_OPACITY: &str = "0.3";

/// Width and height of the SVG document, margin included.
pub fn size(board: &Board) -> (usize, usize) {
    (
        (board.home_length() + board.track_length() + board.steps_to_goal()) * CELL_SIZE
            + 2 * MARGIN,
        board.player_count() * CELL_SIZE + 2 * MARGIN,
    )
}

/// The board as an SVG document: the rows top to bottom, each with its
/// owner's home, its track squares left to right, and its owner's hallway
/// and goal. x = 0 is where the track starts, so the homes are left of it.
/// With `dark`, its colours are for a black background.
pub fn draw(board: &Board, dark: bool) -> String {
    let TrackColors {
        regular_fill,
        regular_border,
        safe_fill,
        safe_border,
    } = if dark { DARK } else { LIGHT };
    let (n, l, g) = (
        board.player_count(),
        board.track_length(),
        board.steps_to_goal(),
    );
    let (width, height) = size(board);
    let (track_w, board_h) = (l * CELL_SIZE, n * CELL_SIZE);
    let home_w = board.home_length() * CELL_SIZE;
    let left = home_w + MARGIN;

    let mut s = String::with_capacity(capacity(board));
    // Writing to a String cannot fail, so the results of write! are ignored.
    let _ = write!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{width}" height="{height}" viewBox="-{left} -{MARGIN} {width} {height}" stroke-width="1">"#
    );

    // One safe column's outline, and one hallway's grid.
    s.push_str(r#"<defs><path id="s" fill="none" d=""#);
    grid(&mut s, 0, 0, 1, n);
    s.push_str(r#""/><path id="h" fill="none" d=""#);
    grid(&mut s, 0, 0, g, 1);
    s.push_str(r#""/></defs>"#);

    // Track fills: the whole track, then each run of safe columns.
    let _ = write!(
        s,
        r#"<rect width="{track_w}" height="{board_h}" fill="{regular_fill}"/>"#
    );
    let _ = write!(s, r#"<g fill="{safe_fill}">"#);
    for (first, count) in runs(board.safe_offsets()) {
        let _ = write!(
            s,
            r#"<rect x="{}" width="{}" height="{board_h}"/>"#,
            first * CELL_SIZE,
            count * CELL_SIZE
        );
    }
    s.push_str("</g>");

    // Track grid, in tiles.
    let _ = write!(s, r#"<g fill="none" stroke="{regular_border}">"#);
    for row in (0..n).step_by(TILE) {
        for column in (0..l).step_by(TILE) {
            s.push_str(r#"<path d=""#);
            grid(
                &mut s,
                column * CELL_SIZE,
                row * CELL_SIZE,
                TILE.min(l - column),
                TILE.min(n - row),
            );
            s.push_str(r#""/>"#);
        }
    }
    s.push_str("</g>");

    // Safe-square outlines, over the regular grid.
    let _ = write!(s, r#"<g stroke="{safe_border}">"#);
    for &column in board.safe_offsets() {
        let _ = write!(s, r##"<use xlink:href="#s" x="{}"/>"##, column * CELL_SIZE);
    }
    s.push_str("</g>");

    // Each player's home, hallway, goal, start and entry markers.
    let center = CELL_SIZE / 2;
    let start_x = board.start_offset() * CELL_SIZE + center;
    let entry_x = (l - 1) * CELL_SIZE + center;
    let goal_x = (l + g - 1) * CELL_SIZE + center;
    let (start_r, goal_r, diamond) = (
        CELL_SIZE as f32 * 0.2,
        CELL_SIZE as f32 * 0.25,
        CELL_SIZE as f32 * 0.22,
    );
    for row in 0..n {
        let color = Board::player_color(row);
        let y = row * CELL_SIZE;
        let cy = y + center;
        let _ = write!(
            s,
            r##"<rect x="-{home_w}" y="{y}" width="{home_w}" height="{CELL_SIZE}" fill="{color}" fill-opacity="{HALLWAY_OPACITY}" stroke="{color}"/><rect x="{track_w}" y="{y}" width="{}" height="{CELL_SIZE}" fill="{color}" fill-opacity="{HALLWAY_OPACITY}"/><use xlink:href="#h" x="{track_w}" y="{y}" stroke="{color}"/><g fill="{color}"><circle cx="{goal_x}" cy="{cy}" r="{goal_r:.1}"/><circle cx="{start_x}" cy="{cy}" r="{start_r:.1}"/><path d="M{entry_x} {:.1}l{diamond:.1} {diamond:.1}l-{diamond:.1} {diamond:.1}l-{diamond:.1}-{diamond:.1}z"/></g>"##,
            g * CELL_SIZE,
            cy as f32 - diamond,
        );
    }

    s.push_str("</svg>");
    s
}

/// A close upper bound on the length of [`draw`], so the string
/// is allocated once.
fn capacity(board: &Board) -> usize {
    let (n, l, g) = (
        board.player_count(),
        board.track_length(),
        board.steps_to_goal(),
    );
    let tiles = n.div_ceil(TILE) * l.div_ceil(TILE);
    let grid_lines = tiles * 2 + n + l + tiles * 2 + n + g + 4;
    1024 + grid_lines * 20 + board.safe_offsets().len() * 80 + n * 540
}

/// Path data for a grid of `cols` × `rows` squares with its top-left corner at
/// (`x`, `y`): every horizontal line, then every vertical line.
fn grid(s: &mut String, x: usize, y: usize, cols: usize, rows: usize) {
    let (w, h) = (cols * CELL_SIZE, rows * CELL_SIZE);
    for r in 0..=rows {
        let _ = write!(s, "M{x} {}h{w}", y + r * CELL_SIZE);
    }
    for c in 0..=cols {
        let _ = write!(s, "M{} {y}v{h}", x + c * CELL_SIZE);
    }
}

/// Runs of consecutive columns in an ascending list, as (first, count).
fn runs(columns: &[usize]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &c in columns {
        match runs.last_mut() {
            Some((first, count)) if *first + *count == c => *count += 1,
            _ => runs.push((c, 1)),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        BoardConfig, Constraints, MAX_HALLWAY_LENGTH, MAX_PAWN_COUNT, MAX_PLAYER_COUNT,
    };

    /// L = 17 and G = 8.
    fn four_player_config() -> BoardConfig {
        BoardConfig {
            player_count: 4,
            hallway_length: 7,
            ..BoardConfig::default()
        }
    }

    fn four_players() -> Board {
        Board::build(&four_player_config()).unwrap()
    }

    #[test]
    fn runs_merge_adjacent_columns() {
        assert_eq!(runs(&[]), []);
        assert_eq!(runs(&[1, 2, 3, 7, 9, 10]), [(1, 3), (7, 1), (9, 2)]);
    }

    #[test]
    fn svg_draws_the_whole_board() {
        let b = four_players();
        let svg = draw(&b, false);
        assert!(svg.starts_with("<svg "));
        assert!(svg.ends_with("</svg>"));
        // Width covers the home and L + G squares, height N rows, plus a 1-unit margin each side.
        assert_eq!(size(&b), ((4 + 25) * CELL_SIZE + 2, 4 * CELL_SIZE + 2));
        assert!(svg.contains(r#"width="582" height="82" viewBox="-81 -1 582 82""#));
        // One outline per safe column, one hallway grid per player.
        assert_eq!(svg.matches("<use ").count(), 3 + 4);
        // Home and hallway fills, goal and start markers, entry diamond: one each per player.
        assert_eq!(svg.matches("fill-opacity").count(), 2 * 4);
        assert_eq!(svg.matches("<circle ").count(), 2 * 4);
        for color in ["#e53935", "#1e88e5", "#43a047", "#fdd835"] {
            assert!(svg.contains(color), "missing {color}");
        }
        assert_eq!(svg.matches('<').count(), svg.matches('>').count());
    }

    #[test]
    fn svg_grows_with_rows_and_columns_not_with_squares() {
        let largest = |players: usize| {
            let config = BoardConfig {
                player_count: players as u32,
                track_length: 9_996, // 588 × 17, the largest that tiles
                hallway_length: MAX_HALLWAY_LENGTH as u32,
                ..BoardConfig::default()
            };
            let mut rules = Constraints::design_rules();
            rules.max_players = MAX_PLAYER_COUNT;
            rules.required_safe_distances.clear();
            Board::build_with(&config, &rules).unwrap()
        };

        let b = largest(15);
        assert_eq!(b.ring_length(), 149_940);
        let svg = draw(&b, false);
        assert!(svg.len() < 1_000_000, "svg is {} bytes", svg.len());

        let svg = draw(&largest(MAX_PLAYER_COUNT), false);
        assert!(svg.len() < 2_000_000, "svg is {} bytes", svg.len());
    }

    #[test]
    fn the_homes_have_a_square_for_each_pawn() {
        for n in 1..=MAX_PAWN_COUNT {
            let config = BoardConfig {
                pawn_count: n as u32,
                ..four_player_config()
            };
            let b = Board::build(&config).unwrap();
            assert_eq!(size(&b).0, (n + 25) * CELL_SIZE + 2);
            let home = format!(r#"<rect x="-{0}" y="0" width="{0}""#, n * CELL_SIZE);
            assert!(draw(&b, false).contains(&home));
        }
    }

    #[test]
    fn dark_svg_only_changes_the_track_colors() {
        let b = Board::build(&BoardConfig::default()).unwrap();
        let dark = draw(&b, true);
        let mut light = draw(&b, false);
        assert_ne!(dark, light);
        for (from, to) in [
            ("#eeeeee", "#1e1e1e"),
            ("#bdbdbd", "#4a4a4a"),
            ("#c8e6c9", "#1b3d1f"),
            ("#66bb6a", "#4c9a50"),
        ] {
            light = light.replace(from, to);
        }
        assert_eq!(dark, light);
    }
}
