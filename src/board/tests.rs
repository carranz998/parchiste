use super::*;
use crate::config::{
    Config, Constraints, PlayerConfig, MAX_HALLWAY_LENGTH, MAX_PLAYER_COUNT, MAX_TRACK_LENGTH,
};
use crate::error::BoardError;

fn test_players(n: usize) -> Vec<PlayerConfig> {
    (0..n)
        .map(|i| PlayerConfig {
            id: format!("p{}", i + 1),
            name: format!("Player {}", i + 1),
        })
        .collect()
}

fn test_config() -> Config {
    Config {
        board: crate::config::BoardConfig {
            player_count: 4,
            track_length: 17,
            hallway_length: 7,
            goal_is_cell: true,
            safe_gap_pattern: vec![5, 5, 7],
            safe_anchor_distance: 10,
            start_offset: None,
            players: test_players(4),
        },
        constraints: Constraints {
            min_players: 2,
            max_players: 15,
            allowed_safe_gaps: vec![5, 7],
            required_safe_distances: vec![10, 20],
            start_must_be_safe: false,
        },
    }
}

fn with_players(n: usize) -> Config {
    let mut c = test_config();
    c.board.player_count = n;
    c.board.players = test_players(n);
    c
}

fn errors_of(config: &Config) -> Vec<BoardError> {
    Board::build(config).expect_err("config should be rejected")
}

#[test]
fn explicit_board_matches_the_design() {
    let b = Board::build(&test_config()).unwrap();
    assert_eq!(b.total_track_squares(), 68);
    assert_eq!(b.safe_offsets(), &[4, 9, 14]);
    assert_eq!(b.steps_to_goal(), 8);
    assert_eq!(b.safe_square_count(), 12);
    assert_eq!(b.trip_length(), 76);
    let starts: Vec<_> = b.players().iter().map(|p| p.start).collect();
    assert_eq!(starts, [16, 33, 50, 67]);
    assert!(b.players().iter().all(|p| p.start == p.entry));
    assert!(!b.is_safe(16));
    assert_eq!(b.hallway(0).len(), 8);
    assert!(b.hallway(0).last().unwrap().is_goal);
}

#[test]
fn custom_safe_start_configuration() {
    let b = Board::build(&{
        let mut c = test_config();
        c.board.hallway_length = 9;
        c.constraints.start_must_be_safe = true;
        c
    })
    .unwrap();
    assert_eq!(b.safe_offsets(), &[6, 11, 16]);
    assert_eq!(b.trip_length(), 78);
    assert!(b.is_safe(b.players()[0].start));
}

#[test]
fn every_player_count_from_2_to_15() {
    for n in 2..=15 {
        let b = Board::build(&with_players(n)).unwrap();
        let t = b.total_track_squares();
        assert_eq!(t, 17 * n);
        let safes: Vec<usize> = (0..t).filter(|&h| b.is_safe(h)).collect();
        assert_eq!(safes.len(), 3 * n);
        for (i, &s) in safes.iter().enumerate() {
            let gap = (safes[(i + 1) % safes.len()] + t - s) % t;
            assert!(gap == 5 || gap == 7, "n = {n}: gap {gap} after square {s}");
        }
        for p in b.players() {
            for d in [10, 15, 20] {
                let index = (p.entry + t - (d - b.steps_to_goal())) % t;
                assert!(b.is_safe(index), "n = {n}, player {}: {d} to go", p.index);
                assert_eq!(
                    b.distance_to_goal(p.index, Position::Track { index }),
                    Some(d)
                );
            }
        }
    }
}

#[test]
fn path_runs_from_start_through_own_entry_to_goal() {
    let b = Board::build(&with_players(6)).unwrap();
    for p in b.players() {
        let path = b.path(p.index);
        assert_eq!(path.len(), b.trip_length() + 1);
        assert_eq!(path[0], Position::Track { index: p.start });
        assert_eq!(
            *path.last().unwrap(),
            Position::Hallway {
                owner: p.index,
                step: 8
            }
        );
        assert_eq!(b.position_at(p.index, b.trip_length() + 1), None);
        for w in path.windows(2) {
            if let (Position::Track { index: a }, Position::Track { index: c }) = (w[0], w[1]) {
                assert_eq!(b.next_track(a), c);
            }
        }
        let k = path
            .iter()
            .position(|q| matches!(q, Position::Hallway { .. }))
            .unwrap();
        assert_eq!(path[k - 1], Position::Track { index: p.entry });
        for (k, q) in path.iter().enumerate() {
            if k > 0 {
                assert_eq!(b.distance_to_goal(p.index, *q), Some(b.trip_length() - k));
            }
        }
    }
}

#[test]
fn goal_as_last_hallway_square() {
    let mut c = test_config();
    c.board.goal_is_cell = false;
    c.board.hallway_length = 8;
    let b = Board::build(&c).unwrap();
    assert_eq!(b.steps_to_goal(), 8);
    assert_eq!(b.safe_offsets(), &[4, 9, 14]);
}

#[test]
fn start_before_entry_adds_the_rest_of_the_row() {
    let mut c = test_config();
    c.board.start_offset = Some(4);
    let b = Board::build(&c).unwrap();
    assert_eq!(b.trip_length(), 68 + 12 + 8);
    assert_eq!(b.players()[1].start, 21);
}

#[test]
fn longer_rows_repeat_the_pattern() {
    let mut c = test_config();
    c.board.track_length = 34;
    let b = Board::build(&c).unwrap();
    assert_eq!(b.safe_offsets(), &[4, 9, 14, 21, 26, 31]);
}

#[test]
fn explicit_test_config_round_trips_through_json() {
    let text = serde_json::to_string(&test_config()).unwrap();
    assert_eq!(Config::from_json(&text).unwrap(), test_config());
}

#[test]
fn rejects_gaps_outside_the_allowed_set() {
    let mut c = test_config();
    c.board.safe_gap_pattern = vec![6, 5, 6];
    assert!(errors_of(&c).contains(&BoardError::GapNotAllowed {
        gap: 6,
        allowed: vec![5, 7]
    }));
}

#[test]
fn rejects_a_pattern_that_does_not_tile_the_row() {
    let mut c = test_config();
    c.board.safe_gap_pattern = vec![5, 5, 5];
    assert!(errors_of(&c).contains(&BoardError::PatternDoesNotTile {
        sum: 15,
        track_length: 17
    }));
}

#[test]
fn rejects_too_many_players() {
    let mut c = test_config();
    c.board.player_count = 16;
    c.board.players.clear();
    let errors = errors_of(&c);
    assert!(errors.contains(&BoardError::PlayerCountOutOfRange {
        n: 16,
        min: 2,
        max: 15
    }));
    assert!(errors.contains(&BoardError::PlayerListLength {
        expected: 16,
        found: 0
    }));
}

#[test]
fn rejects_an_anchor_inside_the_hallway() {
    let mut c = test_config();
    c.board.safe_anchor_distance = 7;
    assert!(errors_of(&c).contains(&BoardError::AnchorInHallway {
        anchor: 7,
        steps_to_goal: 8
    }));
}

#[test]
fn rejects_required_distances_that_miss_the_safe_squares() {
    let mut c = test_config();
    c.board.safe_anchor_distance = 11;
    let errors = errors_of(&c);
    assert!(errors.contains(&BoardError::RequiredDistanceNotSafe {
        distance: 10,
        offset: 14
    }));
    assert!(errors.contains(&BoardError::RequiredDistanceNotSafe {
        distance: 20,
        offset: 4
    }));
}

#[test]
fn rejects_an_unsafe_start_when_a_safe_one_is_required() {
    let mut c = test_config();
    c.constraints.start_must_be_safe = true;
    assert_eq!(errors_of(&c), [BoardError::StartNotSafe { offset: 16 }]);
}

#[test]
fn rejects_bad_start_and_duplicate_players() {
    let mut c = test_config();
    c.board.start_offset = Some(17);
    c.board.players[2].id = "p1".into();
    let errors = errors_of(&c);
    assert!(errors.contains(&BoardError::StartOffsetOutOfRange {
        offset: 17,
        track_length: 17
    }));
    assert!(errors.contains(&BoardError::DuplicatePlayerId("p1".into())));
}

#[test]
fn track_squares_are_derived_on_demand() {
    let b = Board::build(&test_config()).unwrap();
    assert_eq!(b.track().count(), 68);
    let s = b.track_square(16).unwrap();
    assert_eq!((s.row, s.column, s.safe), (0, 16, false));
    assert_eq!((s.start_of, s.entry_of), (Some(0), Some(0)));
    assert!(b.track_square(21).unwrap().safe);
    assert_eq!(b.track_square(68), None);
    assert!(b.hallway(4).is_empty());
}

#[test]
fn rejects_boards_too_large_to_draw() {
    let mut c = with_players(MAX_PLAYER_COUNT + 1);
    c.constraints.max_players = usize::MAX;
    c.board.track_length = MAX_TRACK_LENGTH + 17;
    c.board.hallway_length = MAX_HALLWAY_LENGTH + 1;
    let errors = errors_of(&c);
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
    c.board.track_length = usize::MAX;
    c.board.hallway_length = usize::MAX;
    c.board.safe_gap_pattern = vec![usize::MAX, usize::MAX];
    c.board.safe_anchor_distance = usize::MAX;
    c.constraints.required_safe_distances = vec![usize::MAX];
    assert!(!errors_of(&c).is_empty());

    let mut c = test_config();
    c.board.safe_gap_pattern = vec![usize::MAX, 2];
    c.constraints.allowed_safe_gaps.extend([usize::MAX, 2]);
    assert!(errors_of(&c).contains(&BoardError::PatternDoesNotTile {
        sum: usize::MAX,
        track_length: 17
    }));
}

#[test]
fn svg_draws_the_whole_board() {
    let b = Board::build(&test_config()).unwrap();
    let svg = b.to_svg();
    assert!(svg.starts_with("<svg "));
    assert!(svg.ends_with("</svg>"));
    // Width covers L + G squares, height N rows, plus a 1-unit margin each side.
    assert_eq!(b.svg_size(), (25 * CELL_SIZE + 2, 4 * CELL_SIZE + 2));
    assert!(svg.contains(r#"width="502" height="82""#));
    // One outline per safe column, one hallway grid per player.
    assert_eq!(svg.matches("<use ").count(), 3 + 4);
    // Hallway fill, goal and start markers, entry diamond: one each per player.
    assert_eq!(svg.matches("fill-opacity").count(), 4);
    assert_eq!(svg.matches("<circle ").count(), 2 * 4);
    for color in ["#e53935", "#1e88e5", "#43a047", "#fdd835"] {
        assert!(svg.contains(color), "missing {color}");
    }
    assert_eq!(svg.matches('<').count(), svg.matches('>').count());
}

#[test]
fn svg_grows_with_rows_and_columns_not_with_squares() {
    let mut c = with_players(15);
    c.constraints.max_players = MAX_PLAYER_COUNT;
    c.board.track_length = 9_996; // 588 × 17, the largest that tiles
    c.board.hallway_length = MAX_HALLWAY_LENGTH;
    c.board.safe_anchor_distance = MAX_HALLWAY_LENGTH + 1;
    c.constraints.required_safe_distances.clear();
    let b = Board::build(&c).unwrap();
    assert_eq!(b.total_track_squares(), 149_940);
    let svg = b.to_svg();
    assert!(svg.len() < 1_000_000, "svg is {} bytes", svg.len());

    let mut c = with_players(MAX_PLAYER_COUNT);
    c.constraints.max_players = MAX_PLAYER_COUNT;
    c.board.track_length = 9_996;
    c.board.hallway_length = MAX_HALLWAY_LENGTH;
    c.board.safe_anchor_distance = MAX_HALLWAY_LENGTH + 1;
    c.constraints.required_safe_distances.clear();
    let svg = Board::build(&c).unwrap().to_svg();
    assert!(svg.len() < 2_000_000, "svg is {} bytes", svg.len());
}

#[test]
fn render_board_svg_reports_bad_configs_as_errors() {
    use crate::{render_board_svg, ParchisteError};
    let json = serde_json::to_string(&test_config()).unwrap();
    let out = render_board_svg(json).unwrap();
    assert_eq!((out.width, out.height), (502.0, 82.0));
    assert!(matches!(
        render_board_svg("{".into()),
        Err(ParchisteError::Config(_))
    ));
    let mut c = with_players(15);
    c.board.track_length = 1_000_000;
    let json = serde_json::to_string(&c).unwrap();
    assert!(matches!(
        render_board_svg(json),
        Err(ParchisteError::Build(_))
    ));
}
