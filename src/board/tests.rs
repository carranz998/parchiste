use super::*;
use crate::config::{Config, Constraints, PlayerConfig};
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
    assert_eq!(b.grid_size(), (4, 25));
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
fn grid_cells() {
    let b = Board::build(&test_config()).unwrap();
    assert_eq!(b.grid_cell(Position::Track { index: 16 }), (0, 16));
    assert_eq!(b.grid_cell(Position::Track { index: 17 }), (1, 0));
    assert_eq!(
        b.grid_cell(Position::Hallway { owner: 2, step: 1 }),
        (2, 17)
    );
    assert_eq!(
        b.grid_cell(Position::Hallway { owner: 2, step: 8 }),
        (2, 24)
    );
}

#[test]
fn goal_as_last_hallway_square() {
    let mut c = test_config();
    c.board.goal_is_cell = false;
    c.board.hallway_length = 8;
    let b = Board::build(&c).unwrap();
    assert_eq!(b.steps_to_goal(), 8);
    assert_eq!(b.safe_offsets(), &[4, 9, 14]);
    assert_eq!(b.grid_size(), (4, 25));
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
