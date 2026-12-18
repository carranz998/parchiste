//! The board model: track ring, hallways, players and the path helpers.

use std::collections::HashSet;

use serde::Serialize;

use crate::config::{Config, PlayerConfig};
use crate::error::BoardError;

/// One player's row: who they are and where they start and leave the track.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    /// Row number, 0 to N − 1.
    pub index: usize,
    pub id: String,
    pub name: String,
    /// Track index of the start square.
    pub start: usize,
    /// Track index of the entry square, the last square of the player's row.
    pub entry: usize,
}

/// A square of the shared track. `index` is h = row × L + column.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrackSquare {
    pub index: usize,
    pub row: usize,
    pub column: usize,
    pub safe: bool,
    /// The player who starts here, if any.
    pub start_of: Option<usize>,
    /// The player who turns into their hallway here, if any.
    pub entry_of: Option<usize>,
}

/// A square of a player's hallway. `step` counts from the entry: 1 is the
/// first hallway square, G (steps from entry to goal) is the goal.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HallwayCell {
    pub owner: usize,
    pub step: usize,
    pub is_goal: bool,
    /// Column in the board grid: L + step − 1, right after the track.
    pub column: usize,
}

/// Where a piece can stand.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Position {
    Track { index: usize },
    Hallway { owner: usize, step: usize },
}

/// A built, validated board. Every field is derived from a [`Config`].
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    player_count: usize,
    track_length: usize,
    hallway_length: usize,
    goal_is_cell: bool,
    steps_to_goal: usize,
    safe_offsets: Vec<usize>,
    start_offset: usize,
    players: Vec<Player>,
    track: Vec<TrackSquare>,
    hallways: Vec<Vec<HallwayCell>>,
}

impl Board {
    /// Validates the config and builds the board. All problems found are
    /// returned together, in the order the checks run.
    pub fn build(config: &Config) -> Result<Self, Vec<BoardError>> {
        let b = &config.board;
        let c = &config.constraints;
        let (n, l, h) = (b.player_count, b.track_length, b.hallway_length);
        let mut errors = Vec::new();

        // 1. Players.
        if n < c.min_players || n > c.max_players {
            errors.push(BoardError::PlayerCountOutOfRange {
                n,
                min: c.min_players,
                max: c.max_players,
            });
        }
        let players_cfg: Vec<PlayerConfig> = b.players.clone();
        if players_cfg.len() != n {
            errors.push(BoardError::PlayerListLength {
                expected: n,
                found: players_cfg.len(),
            });
        }
        let mut ids = HashSet::new();
        for p in &players_cfg {
            if !ids.insert(p.id.as_str()) {
                errors.push(BoardError::DuplicatePlayerId(p.id.clone()));
            }
        }

        // 2. Lengths, and the gap pattern tiles a row.
        if l == 0 {
            errors.push(BoardError::TrackLengthZero);
        }
        if h == 0 {
            errors.push(BoardError::HallwayLengthZero);
        }
        let pattern = &b.safe_gap_pattern;
        let pattern_ok = if pattern.is_empty() {
            errors.push(BoardError::EmptyGapPattern);
            false
        } else if pattern.contains(&0) {
            errors.push(BoardError::ZeroGap);
            false
        } else {
            let sum: usize = pattern.iter().sum();
            let tiles = l > 0 && l % sum == 0;
            if !tiles {
                errors.push(BoardError::PatternDoesNotTile {
                    sum,
                    track_length: l,
                });
            }
            tiles
        };

        // 3. Every gap is allowed (the pattern tiles the ring, so row breaks are covered).
        let mut reported = HashSet::new();
        for &gap in pattern {
            if !c.allowed_safe_gaps.contains(&gap) && reported.insert(gap) {
                errors.push(BoardError::GapNotAllowed {
                    gap,
                    allowed: c.allowed_safe_gaps.clone(),
                });
            }
        }

        // 4. The anchor is on the track.
        let g = h + usize::from(b.goal_is_cell);
        let anchor = b.safe_anchor_distance;
        let anchor_ok = anchor >= g;
        if !anchor_ok {
            errors.push(BoardError::AnchorInHallway {
                anchor,
                steps_to_goal: g,
            });
        }
        let safe_offsets =
            (pattern_ok && anchor_ok).then(|| generate_safe_offsets(l, g, pattern, anchor));

        // 5. Required distances land on safe squares.
        for &d in &c.required_safe_distances {
            if d < g {
                errors.push(BoardError::RequiredDistanceInHallway {
                    distance: d,
                    steps_to_goal: g,
                });
            } else if let Some(offsets) = &safe_offsets {
                let offset = offset_at_distance(l, g, d);
                if !offsets.contains(&offset) {
                    errors.push(BoardError::RequiredDistanceNotSafe {
                        distance: d,
                        offset,
                    });
                }
            }
        }

        // 6. The start is on the row, and safe if required.
        let start_offset = b.start_offset.unwrap_or(l.saturating_sub(1));
        if l > 0 && start_offset >= l {
            errors.push(BoardError::StartOffsetOutOfRange {
                offset: start_offset,
                track_length: l,
            });
        } else if c.start_must_be_safe {
            if let Some(offsets) = &safe_offsets {
                if !offsets.contains(&start_offset) {
                    errors.push(BoardError::StartNotSafe {
                        offset: start_offset,
                    });
                }
            }
        }

        if !errors.is_empty() {
            return Err(errors);
        }
        let safe_offsets = safe_offsets.expect("validated above");

        let players = players_cfg
            .into_iter()
            .enumerate()
            .map(|(row, p)| Player {
                index: row,
                id: p.id,
                name: p.name,
                start: row * l + start_offset,
                entry: row * l + l - 1,
            })
            .collect();
        let track = (0..n * l)
            .map(|index| {
                let (row, column) = (index / l, index % l);
                TrackSquare {
                    index,
                    row,
                    column,
                    safe: safe_offsets.contains(&column),
                    start_of: (column == start_offset).then_some(row),
                    entry_of: (column == l - 1).then_some(row),
                }
            })
            .collect();
        let hallways = (0..n)
            .map(|owner| {
                (1..=g)
                    .map(|step| HallwayCell {
                        owner,
                        step,
                        is_goal: step == g,
                        column: l + step - 1,
                    })
                    .collect()
            })
            .collect();

        Ok(Self {
            player_count: n,
            track_length: l,
            hallway_length: h,
            goal_is_cell: b.goal_is_cell,
            steps_to_goal: g,
            safe_offsets,
            start_offset,
            players,
            track,
            hallways,
        })
    }

    pub fn player_count(&self) -> usize {
        self.player_count
    }

    /// L: track squares per row.
    pub fn track_length(&self) -> usize {
        self.track_length
    }

    /// H: hallway squares per player.
    pub fn hallway_length(&self) -> usize {
        self.hallway_length
    }

    pub fn goal_is_cell(&self) -> bool {
        self.goal_is_cell
    }

    /// G: steps from the entry to the goal (H + 1 with a goal cell, else H).
    pub fn steps_to_goal(&self) -> usize {
        self.steps_to_goal
    }

    /// Columns of the safe squares, the same on every row, ascending.
    pub fn safe_offsets(&self) -> &[usize] {
        &self.safe_offsets
    }

    pub fn start_offset(&self) -> usize {
        self.start_offset
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn track(&self) -> &[TrackSquare] {
        &self.track
    }

    /// The hallway of one player, ending in the goal. Empty for an unknown player.
    pub fn hallway(&self, player: usize) -> &[HallwayCell] {
        self.hallways.get(player).map_or(&[], Vec::as_slice)
    }

    /// T = N × L.
    pub fn total_track_squares(&self) -> usize {
        self.track.len()
    }

    pub fn safe_square_count(&self) -> usize {
        self.player_count * self.safe_offsets.len()
    }

    /// (rows, columns) of the board grid: N × (L + G).
    pub fn grid_size(&self) -> (usize, usize) {
        (self.player_count, self.track_length + self.steps_to_goal)
    }

    /// The track square after `index`: the next column, or column 0 of the
    /// next row, or row 0 after the last row.
    pub fn next_track(&self, index: usize) -> usize {
        (index + 1) % self.total_track_squares()
    }

    pub fn is_safe(&self, index: usize) -> bool {
        self.track.get(index).is_some_and(|s| s.safe)
    }

    /// Steps from a player's start to their goal: T + (L − 1 − startOffset) + G.
    /// A start before the entry assumes the rule "enter only after a full lap".
    pub fn trip_length(&self) -> usize {
        self.track_squares_walked() + self.steps_to_goal
    }

    fn track_squares_walked(&self) -> usize {
        self.total_track_squares() + (self.track_length - 1 - self.start_offset)
    }

    /// Where a player's piece stands after `progress` steps from its start,
    /// or `None` past the goal or for an unknown player.
    pub fn position_at(&self, player: usize, progress: usize) -> Option<Position> {
        let p = self.players.get(player)?;
        let walked = self.track_squares_walked();
        if progress <= walked {
            Some(Position::Track {
                index: (p.start + progress) % self.total_track_squares(),
            })
        } else if progress <= walked + self.steps_to_goal {
            Some(Position::Hallway {
                owner: player,
                step: progress - walked,
            })
        } else {
            None
        }
    }

    /// Every square of a player's trip, start first and goal last.
    pub fn path(&self, player: usize) -> Vec<Position> {
        (0..=self.trip_length())
            .map_while(|k| self.position_at(player, k))
            .collect()
    }

    /// Steps from `position` to the player's goal: ((entry − h) mod T) + G on
    /// the track, G − step in their own hallway, `None` in someone else's.
    /// On the track this counts to the next arrival at the entry; for a piece
    /// still on its start square, use [`Board::trip_length`] instead.
    pub fn distance_to_goal(&self, player: usize, position: Position) -> Option<usize> {
        let p = self.players.get(player)?;
        match position {
            Position::Track { index } if index < self.total_track_squares() => {
                let t = self.total_track_squares();
                Some((p.entry + t - index) % t + self.steps_to_goal)
            }
            Position::Hallway { owner, step } if owner == player && step <= self.steps_to_goal => {
                Some(self.steps_to_goal - step)
            }
            _ => None,
        }
    }

    /// (row, column) of a position in the board grid.
    pub fn grid_cell(&self, position: Position) -> (usize, usize) {
        match position {
            Position::Track { index } => (index / self.track_length, index % self.track_length),
            Position::Hallway { owner, step } => (owner, self.track_length + step - 1),
        }
    }
}

/// Column of the square `distance` steps from the goal on the owner's row (or a row before it).
fn offset_at_distance(l: usize, g: usize, distance: usize) -> usize {
    let back = (distance - g) % l;
    (l - 1 + l - back) % l
}

/// a₀ = ((L − 1) − (D₀ − G)) mod L, then each next offset is the previous one
/// minus the next gap, mod L, through the pattern L ÷ sum(pattern) times.
fn generate_safe_offsets(l: usize, g: usize, pattern: &[usize], anchor: usize) -> Vec<usize> {
    let repeats = l / pattern.iter().sum::<usize>();
    let mut a = offset_at_distance(l, g, anchor);
    let mut offsets = Vec::with_capacity(repeats * pattern.len());
    for _ in 0..repeats {
        for &gap in pattern {
            offsets.push(a);
            a = (a + l - gap % l) % l;
        }
    }
    offsets.sort_unstable();
    offsets.dedup();
    offsets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Constraints, PlayerConfig};

    fn test_players(n: usize) -> Vec<PlayerConfig> {
        (0..n).map(|i| PlayerConfig { id: format!("p{}", i + 1), name: format!("Player {}", i + 1) }).collect()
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
        let b = Board::build(&{ let mut c = test_config(); c.board.hallway_length = 9; c.constraints.start_must_be_safe = true; c }).unwrap();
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
}
