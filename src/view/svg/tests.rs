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
