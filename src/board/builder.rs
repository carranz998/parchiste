//! Board validation and construction from a [`BoardConfig`].

use std::collections::HashSet;

use crate::config::{
    BoardConfig, Constraints, MAX_HALLWAY_LENGTH, MAX_PAWN_COUNT, MAX_PLAYER_COUNT,
    MAX_TRACK_LENGTH,
};
use crate::error::BoardError;

use super::Board;

/// Widens a parameter from the app; every u32 fits in usize on its targets.
fn size(value: u32) -> usize {
    value as usize
}

impl Board {
    /// Validates the parameters against the design rules and builds the board.
    pub fn build(config: &BoardConfig) -> Result<Self, Vec<BoardError>> {
        Self::build_with(config, &Constraints::design_rules())
    }

    /// Validates the parameters `b` against the rules `c` and builds it. All
    /// problems found are returned together, in the order the checks run.
    pub(super) fn build_with(b: &BoardConfig, c: &Constraints) -> Result<Self, Vec<BoardError>> {
        let (n, l, h) = (
            size(b.player_count),
            size(b.track_length),
            size(b.hallway_length),
        );
        let pattern: Vec<usize> = b.safe_gap_pattern.iter().copied().map(size).collect();
        let anchor = size(b.safe_anchor_distance);
        let mut errors = Vec::new();

        errors.extend(validate_player_count(n, c.min_players, c.max_players));

        let pawn_count = size(b.pawn_count);
        if !(1..=MAX_PAWN_COUNT).contains(&pawn_count) {
            errors.push(BoardError::PawnCountOutOfRange {
                n: pawn_count,
                max: MAX_PAWN_COUNT,
            });
        }

        let (len_errors, pattern_ok) = validate_lengths_and_pattern(l, h, &pattern);
        errors.extend(len_errors);

        errors.extend(validate_gap_constraints(&pattern, &c.allowed_safe_gaps));

        let g = h.saturating_add(usize::from(b.goal_is_cell));
        let (anchor_errors, anchor_ok) = validate_anchor(anchor, g);
        errors.extend(anchor_errors);

        let safe_offsets =
            (pattern_ok && anchor_ok).then(|| generate_safe_offsets(l, g, &pattern, anchor));

        errors.extend(validate_required_distances(
            &c.required_safe_distances,
            g,
            l,
            safe_offsets.as_deref(),
        ));

        let start_offset = b.start_offset.map_or(l.saturating_sub(1), size);
        errors.extend(validate_start_offset(
            start_offset,
            l,
            c.start_must_be_safe,
            safe_offsets.as_deref(),
        ));

        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(Board {
            player_count: n,
            pawn_count,
            track_length: l,
            steps_to_goal: g,
            safe_offsets: safe_offsets.expect("validated above"),
            start_offset,
        })
    }
}

fn validate_player_count(n: usize, min: usize, max: usize) -> Vec<BoardError> {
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
