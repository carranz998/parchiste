use super::*;
use crate::config::{
    BoardConfig, Constraints, MAX_HALLWAY_LENGTH, MAX_PAWN_COUNT, MAX_PLAYER_COUNT,
    MAX_TRACK_LENGTH,
};
use crate::error::BoardError;

/// Board parameters plus the rules they are checked against, so a test can
/// loosen or tighten the rules.
struct Case {
    board: BoardConfig,
    rules: Constraints,
}

impl Case {
    fn build(&self) -> Result<Board, Vec<BoardError>> {
        Board::build_with(&self.board, &self.rules)
    }

    fn errors(&self) -> Vec<BoardError> {
        self.build().expect_err("config should be rejected")
    }
}

fn test_config() -> Case {
    Case {
        board: BoardConfig {
            player_count: 4,
            pawn_count: 4,
            track_length: 17,
            hallway_length: 7,
            goal_is_cell: true,
            safe_gap_pattern: vec![7, 5, 5],
            start_offset: None,
        },
        rules: Constraints::design_rules(),
    }
}

fn with_players(n: u32) -> Case {
    let mut c = test_config();
    c.board.player_count = n;
    c
}

#[test]
fn default_board_follows_the_design_rules() {
    let b = Board::build(&BoardConfig::default()).unwrap();
    assert_eq!(b.player_count, 6);
    assert_eq!(b.safe_offsets, [6, 11, 16]);
}

#[test]
fn explicit_board_matches_the_design() {
    let b = test_config().build().unwrap();
    assert_eq!(b.safe_offsets, [4, 9, 14]);
    assert_eq!(b.steps_to_goal, 8);
    assert_eq!(b.start_offset, 16);
    assert_eq!(b.player_count, 4);
}

#[test]
fn custom_safe_start_configuration() {
    let mut c = test_config();
    c.board.hallway_length = 9;
    c.rules.start_must_be_safe = true;
    let b = c.build().unwrap();
    assert_eq!(b.safe_offsets, [6, 11, 16]);
    assert!(b.safe_offsets.contains(&b.start_offset));
}

#[test]
fn every_player_count_from_2_to_15() {
    for n in 2..=15 {
        let b = with_players(n).build().unwrap();
        let t = b.player_count * b.track_length;
        assert_eq!(t, 17 * n as usize);
        let safes: Vec<usize> = (0..t)
            .filter(|&h| b.safe_offsets.contains(&(h % b.track_length)))
            .collect();
        assert_eq!(safes.len(), 3 * n as usize);
        for (i, &s) in safes.iter().enumerate() {
            let gap = (safes[(i + 1) % safes.len()] + t - s) % t;
            assert!(gap == 5 || gap == 7, "n = {n}: gap {gap} after square {s}");
        }
        // 10, 15 and 20 squares to go, counted back from the entry.
        let entry = b.track_length - 1;
        for d in [10, 15, 20] {
            let column = entry - (d - b.steps_to_goal);
            assert!(b.safe_offsets.contains(&column), "n = {n}: {d} to go");
        }
    }
}

#[test]
fn goal_as_last_hallway_square() {
    let mut c = test_config();
    c.board.goal_is_cell = false;
    c.board.hallway_length = 8;
    let b = c.build().unwrap();
    assert_eq!(b.steps_to_goal, 8);
    assert_eq!(b.safe_offsets, [4, 9, 14]);
}

#[test]
fn explicit_start_offset_is_kept() {
    let mut c = test_config();
    c.board.start_offset = Some(4);
    assert_eq!(c.build().unwrap().start_offset, 4);
}

#[test]
fn longer_rows_repeat_the_pattern() {
    let mut c = test_config();
    c.board.track_length = 34;
    assert_eq!(c.build().unwrap().safe_offsets, [4, 9, 14, 21, 26, 31]);
}

#[test]
fn rejects_gaps_outside_the_allowed_set() {
    let mut c = test_config();
    c.board.safe_gap_pattern = vec![6, 5, 6];
    assert!(c.errors().contains(&BoardError::GapNotAllowed {
        gap: 6,
        allowed: vec![5, 7]
    }));
}

#[test]
fn rejects_a_pattern_that_does_not_tile_the_row() {
    let mut c = test_config();
    c.board.safe_gap_pattern = vec![5, 5, 5];
    assert!(c.errors().contains(&BoardError::PatternDoesNotTile {
        sum: 15,
        track_length: 17
    }));
}

#[test]
fn rejects_player_counts_outside_the_rules() {
    for n in [0, 1, 16] {
        assert_eq!(
            with_players(n).errors(),
            [BoardError::PlayerCountOutOfRange {
                n: n as usize,
                min: 2,
                max: 15
            }]
        );
    }
}

#[test]
fn rejects_a_hallway_that_covers_a_required_distance() {
    let mut c = test_config();
    c.board.hallway_length = 20;
    assert_eq!(
        c.errors(),
        [BoardError::RequiredDistanceInHallway {
            distance: 20,
            steps_to_goal: 21
        }]
    );
}

#[test]
fn ten_squares_to_go_need_not_be_safe() {
    // Safe at 20, 25 and 30 squares to go.
    let mut c = test_config();
    c.board.safe_gap_pattern = vec![5, 5, 7];
    assert_eq!(c.build().unwrap().safe_offsets, [4, 11, 16]);

    // The hallway covers it.
    let mut c = test_config();
    c.board.hallway_length = 12;
    assert_eq!(c.build().unwrap().safe_offsets, [2, 9, 14]);
}

#[test]
fn rejects_required_distances_that_miss_the_safe_squares() {
    let mut c = test_config();
    // Safe at 20, 25 and 30 squares to go, so not at 10.
    c.board.safe_gap_pattern = vec![5, 5, 7];
    c.rules.required_safe_distances = vec![20, 10];
    assert_eq!(
        c.errors(),
        [BoardError::RequiredDistanceNotSafe {
            distance: 10,
            offset: 14
        }]
    );
}

#[test]
fn rejects_an_unsafe_start_when_a_safe_one_is_required() {
    let mut c = test_config();
    c.rules.start_must_be_safe = true;
    assert_eq!(c.errors(), [BoardError::StartNotSafe { offset: 16 }]);
}

#[test]
fn rejects_a_start_off_the_row() {
    let mut c = test_config();
    c.board.start_offset = Some(17);
    assert_eq!(
        c.errors(),
        [BoardError::StartOffsetOutOfRange {
            offset: 17,
            track_length: 17
        }]
    );
}

#[test]
fn rejects_boards_too_large_to_draw() {
    let mut c = with_players(MAX_PLAYER_COUNT as u32 + 1);
    c.rules.max_players = usize::MAX;
    c.board.track_length = MAX_TRACK_LENGTH as u32 + 17;
    c.board.hallway_length = MAX_HALLWAY_LENGTH as u32 + 1;
    let errors = c.errors();
    for (field, value, max) in [
        ("playerCount", MAX_PLAYER_COUNT + 1, MAX_PLAYER_COUNT),
        ("trackLength", MAX_TRACK_LENGTH + 17, MAX_TRACK_LENGTH),
        ("hallwayLength", MAX_HALLWAY_LENGTH + 1, MAX_HALLWAY_LENGTH),
    ] {
        assert!(errors.contains(&BoardError::TooLarge { field, value, max }));
    }
}

#[test]
fn huge_values_are_rejected_without_overflowing() {
    let mut c = test_config();
    c.board.player_count = u32::MAX;
    c.board.track_length = u32::MAX;
    c.board.hallway_length = u32::MAX;
    c.board.safe_gap_pattern = vec![u32::MAX, u32::MAX];
    c.board.start_offset = Some(u32::MAX);
    c.rules.required_safe_distances = vec![usize::MAX];
    assert!(!c.errors().is_empty());

    let mut c = test_config();
    c.board.safe_gap_pattern = vec![u32::MAX, 2];
    c.rules.allowed_safe_gaps.extend([u32::MAX as usize, 2]);
    assert!(c.errors().contains(&BoardError::PatternDoesNotTile {
        sum: u32::MAX as usize + 2,
        track_length: 17
    }));
}

#[test]
fn svg_draws_the_whole_board() {
    let b = test_config().build().unwrap();
    let svg = b.to_svg(false);
    assert!(svg.starts_with("<svg "));
    assert!(svg.ends_with("</svg>"));
    // Width covers the home and L + G squares, height N rows, plus a 1-unit margin each side.
    assert_eq!(b.svg_size(), ((4 + 25) * CELL_SIZE + 2, 4 * CELL_SIZE + 2));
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
        let mut c = with_players(players as u32);
        c.rules.max_players = MAX_PLAYER_COUNT;
        c.board.track_length = 9_996; // 588 × 17, the largest that tiles
        c.board.hallway_length = MAX_HALLWAY_LENGTH as u32;
        c.rules.required_safe_distances.clear();
        c.build().unwrap()
    };

    let b = largest(15);
    assert_eq!(b.player_count * b.track_length, 149_940);
    let svg = b.to_svg(false);
    assert!(svg.len() < 1_000_000, "svg is {} bytes", svg.len());

    let svg = largest(MAX_PLAYER_COUNT).to_svg(false);
    assert!(svg.len() < 2_000_000, "svg is {} bytes", svg.len());
}

#[test]
fn pawn_count_has_limits_and_sets_the_length_of_the_homes() {
    for n in [0, MAX_PAWN_COUNT + 1] {
        let mut c = test_config();
        c.board.pawn_count = n as u32;
        let max = MAX_PAWN_COUNT;
        assert_eq!(c.errors(), [BoardError::PawnCountOutOfRange { n, max }]);
    }
    for n in 1..=MAX_PAWN_COUNT {
        let mut c = test_config();
        c.board.pawn_count = n as u32;
        let b = c.build().unwrap();
        assert_eq!(b.svg_size().0, (n + 25) * CELL_SIZE + 2);
        let home = format!(r#"<rect x="-{0}" y="0" width="{0}""#, n * CELL_SIZE);
        assert!(b.to_svg(false).contains(&home));
    }
}

#[test]
fn render_board_svg_reports_rule_breaks_as_errors() {
    use crate::ffi::{default_board_config, render_board_svg, ParchisteError};
    let out = render_board_svg(default_board_config(), false).unwrap();
    // Default: a home of 4, L = 17, G = 10, N = 6.
    assert_eq!((out.width, out.height), (622.0, 122.0));

    let mut c = default_board_config();
    c.track_length = 1_000_000;
    let Err(ParchisteError::Build(message)) = render_board_svg(c, false) else {
        panic!("an oversized board should be rejected");
    };
    assert!(message.contains("trackLength is 1000000"), "{message}");
}

#[test]
fn dark_svg_only_changes_the_track_colors() {
    let b = Board::build(&crate::ffi::default_board_config()).unwrap();
    let dark = b.to_svg(true);
    let mut light = b.to_svg(false);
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
