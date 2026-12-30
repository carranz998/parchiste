//! A match as text, to go on with it later.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::BoardConfig;
use crate::rules::{Match, Stage};

/// The format of [`save`], and the rules it is about. A match saved with
/// another number cannot be resumed: add one when a field of the state changes
/// what it means, or an ability changes its number or is deleted.
pub const SAVE_VERSION: u32 = 6;

/// Only the version of a saved match, to check it before reading the rest.
#[derive(Deserialize)]
struct SavedVersion {
    version: u32,
}

/// A saved match. `S` is a [`Match`], or a reference to one.
#[derive(Serialize, Deserialize)]
pub struct Saved<S> {
    version: u32,
    pub config: BoardConfig,
    pub dice_sides: u32,
    pub state: S,
}

/// Why a saved match cannot be read.
#[derive(Debug)]
pub enum SaveError {
    Damaged,
    OtherVersion,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Damaged => "The saved match is damaged.",
            Self::OtherVersion => "The match was saved by another version of the app.",
        })
    }
}

/// The whole match as text, or `None` once it is over: there is nothing to
/// resume.
pub fn save(config: &BoardConfig, dice_sides: u32, state: &Match) -> Option<String> {
    if state.stage == Stage::Over {
        return None;
    }
    let saved = Saved {
        version: SAVE_VERSION,
        config: config.clone(),
        dice_sides,
        state,
    };
    Some(serde_json::to_string(&saved).expect("a match can always be written"))
}

/// Reads what [`save`] returned. The match still has to be put on its board:
/// see [`Match::placed_on`].
pub fn read(text: &str) -> Result<Saved<Match>, SaveError> {
    let damaged = |_| SaveError::Damaged;
    let SavedVersion { version } = serde_json::from_str(text).map_err(damaged)?;
    if version != SAVE_VERSION {
        return Err(SaveError::OtherVersion);
    }
    serde_json::from_str(text).map_err(damaged)
}
