//! Board validation and construction from a [`Config`].

use std::collections::HashSet;

use crate::config::{Config, PlayerConfig};
use crate::error::BoardError;

use super::{Board, HallwayCell, Player, TrackSquare};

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
