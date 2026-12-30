//! Writing a match down to go on with it later.
//!
//! All of [`Match`] is saved but its board, which never changes and can be
//! built again. That includes a question in progress, with the copy of the
//! match its action is done again from: see [`super::ask`].

use std::sync::Arc;

use crate::board::Board;

use super::Match;

impl Match {
    /// Puts a match that was just read on its board.
    pub fn placed_on(mut self, board: Arc<Board>) -> Self {
        self.replay.place_on(&board);
        self.board = board;
        self.abilities.learn();
        self
    }
}

/// Saves a map as a list of pairs: the keys of a JSON object can only be text.
pub(super) mod pairs {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<K: Serialize, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(map)
    }

    pub fn deserialize<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let pairs = Vec::<(K, V)>::deserialize(deserializer)?;
        Ok(pairs.into_iter().collect())
    }
}

#[cfg(test)]
mod tests;
