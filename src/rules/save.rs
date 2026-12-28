//! Writing a match down to go on with it later.
//!
//! All of [`Match`] is saved but its board, which never changes and can be
//! built again. That includes a question in progress, with the copy of the
//! match its action is done again from: see [`ask`].

use super::*;

impl Match {
    /// Puts a match that was just read on its board.
    pub fn placed_on(mut self, board: Arc<Board>) -> Self {
        if let Some(mut paused) = self.paused.take() {
            paused.saved = paused.saved.placed_on(Arc::clone(&board));
            self.paused = Some(paused);
        }
        self.board = board;
        self.learn();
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
mod tests {
    use super::super::ability_tests::{any_ability, board_for, step, Luck};
    use super::*;

    /// Matches with random abilities go on in the same way when they are saved
    /// and resumed before every step, with any question or effect in progress.
    #[test]
    fn a_match_resumed_at_every_step_goes_on_the_same() {
        let text = |g: &Match| serde_json::to_string(g).unwrap();
        let mut asked = 0;
        for seed in 0..150 {
            let mut g = Match::new(board_for(3, 4));
            let mut luck = Luck::new(seed);
            for who in g.all_pawns().collect::<Vec<_>>() {
                let id = any_ability(&mut luck);
                g.set_kit(who, vec![id]);
            }
            g.go(Todo::Start, &mut || 3);
            let mut twin = g.clone();
            let mut lucks = [Luck::new(seed + 500), Luck::new(seed + 900)];
            let mut twin_lucks = [Luck::new(seed + 500), Luck::new(seed + 900)];
            for _ in 0..200 {
                asked += usize::from(g.asking().is_some());
                let board = Arc::clone(&g.board);
                twin = serde_json::from_str::<Match>(&text(&twin))
                    .unwrap()
                    .placed_on(board);
                let [luck, die] = &mut lucks;
                let more = step(&mut g, luck, die);
                let [luck, die] = &mut twin_lucks;
                assert_eq!(step(&mut twin, luck, die), more);
                assert_eq!(text(&twin), text(&g), "seed {seed}");
                assert_eq!(twin.message(), g.message());
                g.take_walks();
                twin.take_walks();
                if !more {
                    break;
                }
            }
        }
        assert!(asked > 100, "only {asked} questions");
    }
}
