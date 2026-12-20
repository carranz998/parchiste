//! Board validation and construction from a [`Config`].

use std::collections::HashSet;

use crate::config::{Config, PlayerConfig, MAX_HALLWAY_LENGTH, MAX_PLAYER_COUNT, MAX_TRACK_LENGTH};
use crate::error::BoardError;

use super::{Board, Player};

impl Board {
    /// Validates the config and builds the board. All problems found are
    /// returned together, in the order the checks run.
    pub fn build(config: &Config) -> Result<Self, Vec<BoardError>> {
        let b = &config.board;
        let c = &config.constraints;
        let (n, l, h) = (b.player_count, b.track_length, b.hallway_length);
        let mut errors = Vec::new();

        let players_cfg: Vec<PlayerConfig> = b.players.clone();
        errors.extend(validate_players(
            &players_cfg,
            n,
            c.min_players,
            c.max_players,
        ));

        let pattern = &b.safe_gap_pattern;
        let (len_errors, pattern_ok) = validate_lengths_and_pattern(l, h, pattern);
        errors.extend(len_errors);

        errors.extend(validate_gap_constraints(pattern, &c.allowed_safe_gaps));

        let g = h.saturating_add(usize::from(b.goal_is_cell));
        let (anchor_errors, anchor_ok) = validate_anchor(b.safe_anchor_distance, g);
        errors.extend(anchor_errors);

        let safe_offsets = (pattern_ok && anchor_ok)
            .then(|| generate_safe_offsets(l, g, pattern, b.safe_anchor_distance));

        errors.extend(validate_required_distances(
            &c.required_safe_distances,
            g,
            l,
            safe_offsets.as_deref(),
        ));

        let start_offset = b.start_offset.unwrap_or(l.saturating_sub(1));
        errors.extend(validate_start_offset(
            start_offset,
            l,
            c.start_must_be_safe,
            safe_offsets.as_deref(),
        ));

        if !errors.is_empty() {
            return Err(errors);
        }
        let safe_offsets = safe_offsets.expect("validated above");

        Ok(construct_board(
            players_cfg,
            n,
            l,
            h,
            b.goal_is_cell,
            g,
            &safe_offsets,
            start_offset,
        ))
    }
}

fn validate_players(
    players_cfg: &[PlayerConfig],
    n: usize,
    min: usize,
    max: usize,
) -> Vec<BoardError> {
    let mut errors = Vec::new();
    if n < min || n > max {
        errors.push(BoardError::PlayerCountOutOfRange { n, min, max });
    }
    if n > MAX_PLAYER_COUNT {
        errors.push(BoardError::TooLarge {
            field: "playerCount",
            value: n,
            max: MAX_PLAYER_COUNT,
        });
    }
    if players_cfg.len() != n {
        errors.push(BoardError::PlayerListLength {
            expected: n,
            found: players_cfg.len(),
        });
    }
    let mut ids = HashSet::new();
    for p in players_cfg {
        if !ids.insert(p.id.as_str()) {
            errors.push(BoardError::DuplicatePlayerId(p.id.clone()));
        }
    }
    errors
}

fn validate_lengths_and_pattern(
    track_length: usize,
    hallway_length: usize,
    pattern: &[usize],
) -> (Vec<BoardError>, bool) {
    let mut errors = Vec::new();
    if track_length == 0 {
        errors.push(BoardError::TrackLengthZero);
    }
    let track_too_long = track_length > MAX_TRACK_LENGTH;
    if track_too_long {
        errors.push(BoardError::TooLarge {
            field: "trackLength",
            value: track_length,
            max: MAX_TRACK_LENGTH,
        });
    }
    if hallway_length == 0 {
        errors.push(BoardError::HallwayLengthZero);
    }
    if hallway_length > MAX_HALLWAY_LENGTH {
        errors.push(BoardError::TooLarge {
            field: "hallwayLength",
            value: hallway_length,
            max: MAX_HALLWAY_LENGTH,
        });
    }
    // An oversized row is never tiled: that would allocate its safe squares.
    let pattern_ok = if track_too_long {
        false
    } else if pattern.is_empty() {
        errors.push(BoardError::EmptyGapPattern);
        false
    } else if pattern.contains(&0) {
        errors.push(BoardError::ZeroGap);
        false
    } else {
        // Saturates instead of overflowing; a saturated sum never divides L.
        let sum = pattern
            .iter()
            .fold(0usize, |acc, &gap| acc.saturating_add(gap));
        let tiles = track_length > 0 && track_length.is_multiple_of(sum);
        if !tiles {
            errors.push(BoardError::PatternDoesNotTile { sum, track_length });
        }
        tiles
    };
    (errors, pattern_ok)
}

fn validate_gap_constraints(pattern: &[usize], allowed: &[usize]) -> Vec<BoardError> {
    let mut errors = Vec::new();
    let mut reported = HashSet::new();
    for &gap in pattern {
        if !allowed.contains(&gap) && reported.insert(gap) {
            errors.push(BoardError::GapNotAllowed {
                gap,
                allowed: allowed.to_vec(),
            });
        }
    }
    errors
}

fn validate_anchor(anchor: usize, steps_to_goal: usize) -> (Vec<BoardError>, bool) {
    let mut errors = Vec::new();
    let anchor_ok = anchor >= steps_to_goal;
    if !anchor_ok {
        errors.push(BoardError::AnchorInHallway {
            anchor,
            steps_to_goal,
        });
    }
    (errors, anchor_ok)
}

fn validate_required_distances(
    required: &[usize],
    steps_to_goal: usize,
    track_length: usize,
    safe_offsets: Option<&[usize]>,
) -> Vec<BoardError> {
    let mut errors = Vec::new();
    for &d in required {
        if d < steps_to_goal {
            errors.push(BoardError::RequiredDistanceInHallway {
                distance: d,
                steps_to_goal,
            });
        } else if let Some(offsets) = safe_offsets {
            let offset = offset_at_distance(track_length, steps_to_goal, d);
            if !offsets.contains(&offset) {
                errors.push(BoardError::RequiredDistanceNotSafe {
                    distance: d,
                    offset,
                });
            }
        }
    }
    errors
}

fn validate_start_offset(
    start_offset: usize,
    track_length: usize,
    start_must_be_safe: bool,
    safe_offsets: Option<&[usize]>,
) -> Vec<BoardError> {
    let mut errors = Vec::new();
    if track_length > 0 && start_offset >= track_length {
        errors.push(BoardError::StartOffsetOutOfRange {
            offset: start_offset,
            track_length,
        });
    } else if start_must_be_safe {
        if let Some(offsets) = safe_offsets {
            if !offsets.contains(&start_offset) {
                errors.push(BoardError::StartNotSafe {
                    offset: start_offset,
                });
            }
        }
    }
    errors
}

#[allow(clippy::too_many_arguments)]
fn construct_board(
    players_cfg: Vec<PlayerConfig>,
    n: usize,
    l: usize,
    h: usize,
    goal_is_cell: bool,
    g: usize,
    safe_offsets: &[usize],
    start_offset: usize,
) -> Board {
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
    Board {
        player_count: n,
        track_length: l,
        hallway_length: h,
        goal_is_cell,
        steps_to_goal: g,
        safe_offsets: safe_offsets.to_vec(),
        start_offset,
        players,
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
