//! Reasons a config cannot become a board.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardError {
    PlayerCountOutOfRange {
        n: usize,
        min: usize,
        max: usize,
    },
    PlayerListLength {
        expected: usize,
        found: usize,
    },
    DuplicatePlayerId(String),
    TooLarge {
        field: &'static str,
        value: usize,
        max: usize,
    },
    TrackLengthZero,
    HallwayLengthZero,
    EmptyGapPattern,
    ZeroGap,
    PatternDoesNotTile {
        sum: usize,
        track_length: usize,
    },
    GapNotAllowed {
        gap: usize,
        allowed: Vec<usize>,
    },
    AnchorInHallway {
        anchor: usize,
        steps_to_goal: usize,
    },
    RequiredDistanceInHallway {
        distance: usize,
        steps_to_goal: usize,
    },
    RequiredDistanceNotSafe {
        distance: usize,
        offset: usize,
    },
    StartOffsetOutOfRange {
        offset: usize,
        track_length: usize,
    },
    StartNotSafe {
        offset: usize,
    },
}

impl fmt::Display for BoardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use BoardError::*;
        match self {
            PlayerCountOutOfRange { n, min, max } => {
                write!(f, "playerCount is {n}; it must be between {min} and {max}")
            }
            PlayerListLength { expected, found } => {
                write!(f, "players has {found} entries; playerCount needs {expected}")
            }
            DuplicatePlayerId(id) => write!(f, "player id {id:?} is used more than once"),
            TooLarge { field, value, max } => {
                write!(f, "{field} is {value}; it can be at most {max}")
            }
            TrackLengthZero => write!(f, "trackLength must be at least 1"),
            HallwayLengthZero => write!(f, "hallwayLength must be at least 1"),
            EmptyGapPattern => write!(f, "safeGapPattern must have at least one gap"),
            ZeroGap => write!(f, "safeGapPattern cannot contain a gap of 0"),
            PatternDoesNotTile { sum, track_length } => write!(
                f,
                "safeGapPattern sums to {sum}, which does not divide trackLength {track_length}"
            ),
            GapNotAllowed { gap, allowed } => {
                write!(f, "gap {gap} is not in allowedSafeGaps {allowed:?}")
            }
            AnchorInHallway { anchor, steps_to_goal } => write!(
                f,
                "safeAnchorDistance {anchor} is inside the hallway; it must be at least {steps_to_goal}"
            ),
            RequiredDistanceInHallway { distance, steps_to_goal } => write!(
                f,
                "required safe distance {distance} is inside the hallway (entry is {steps_to_goal} from the goal)"
            ),
            RequiredDistanceNotSafe { distance, offset } => write!(
                f,
                "{distance} to go is square {offset} of the row, which is not safe"
            ),
            StartOffsetOutOfRange { offset, track_length } => write!(
                f,
                "startOffset {offset} is off the row; it must be 0 to {}",
                track_length - 1
            ),
            StartNotSafe { offset } => {
                write!(f, "startMustBeSafe is set but the start, square {offset}, is not safe")
            }
        }
    }
}

impl std::error::Error for BoardError {}

/// Formats the reasons a board can't be built, one per line.
pub fn describe_build_errors(errors: &[BoardError]) -> String {
    let mut text = String::from("The board can't be built:");
    for e in errors {
        text.push_str(&format!("\n  - {e}"));
    }
    text
}
