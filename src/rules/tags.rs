//! The tags the abilities are searched by.
//!
//! `tags.txt` has the tags of one ability per line, in the order of
//! `abilities.txt`. Each tag belongs to one dimension.

use super::catalog::{self, Ability, GROUPS};

/// Every dimension, with its tags.
pub const DIMENSIONS: [(&str, &[&str]); 10] = [
    (
        "Effect",
        &[
            "move",
            "move-backward",
            "jump",
            "push-pull",
            "swap-places",
            "capture",
            "send-home",
            "protect",
            "block",
            "pass-barrier",
            "change-safety",
            "exit-home",
            "enter-hallway",
            "reach-home",
            "extra-roll",
            "reroll",
            "modify-roll",
            "bonus-move",
            "gain-points",
            "keep-points",
            "drain-points",
            "transfer-points",
            "key-cost",
            "transfer-key",
            "save-key",
            "destroy-key",
            "pass-boost",
            "force-duel",
            "duel-bonus",
            "restrict-foe",
            "cancel",
            "place-marker",
            "copy-ability",
            "change-ability",
            "reveal",
            "setup",
        ],
    ),
    (
        "Trigger",
        &[
            "passive",
            "activated",
            "game-start",
            "turn-start",
            "turn-end",
            "foe-turn",
            "on-roll",
            "on-exit",
            "on-move",
            "on-foe-move",
            "on-capture",
            "on-captured",
            "on-bonus",
            "on-bank",
            "on-donate",
            "on-hand-over",
            "on-pass",
            "on-duel",
            "on-intercept",
            "on-key-forged",
            "on-key-lost",
            "on-enter-hallway",
            "on-reach-home",
            "on-foe-ability",
        ],
    ),
    (
        "Location",
        &[
            "at-home",
            "start-cell",
            "foe-start-cell",
            "main-track",
            "safe-square",
            "hallway-entrance",
            "hallway",
            "finished",
        ],
    ),
    (
        "Pawn state",
        &[
            "carrier",
            "loaded",
            "empty",
            "in-barrier",
            "front-pawn",
            "last-pawn",
            "alone",
            "with-allies",
        ],
    ),
    ("Team state", &["no-key", "has-key", "behind", "leading"]),
    (
        "Target",
        &[
            "self",
            "ally",
            "own-carrier",
            "whole-team",
            "foe",
            "foe-carrier",
            "any-pawn",
            "cell",
        ],
    ),
    ("Range", &["same-cell", "adjacent", "nearby", "anywhere"]),
    (
        "Limit",
        &[
            "unlimited",
            "once-per-turn",
            "once-per-key",
            "once-per-game",
            "recharges",
        ],
    ),
    (
        "Drawback",
        &[
            "cannot-capture",
            "no-capture-bonus",
            "not-as-carrier",
            "points-capped",
            "costs-roll",
            "costs-points",
        ],
    ),
    (
        "Playstyle",
        &[
            "aggressive",
            "defensive",
            "support",
            "economy",
            "mobility",
            "control",
            "disruption",
            "gamble",
            "comeback",
        ],
    ),
];

/// How many of the chosen tags of a group an ability must have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum TagMatch {
    /// At least one of them.
    Any,
    /// Every one of them.
    All,
    /// Not a single one of them.
    None,
}

/// The tags chosen in one group, and how to combine them.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TagFilter {
    pub tags: Vec<String>,
    pub matching: TagMatch,
}

impl TagFilter {
    /// Without any tags, it lets every ability through.
    fn accepts(&self, ability: &Ability) -> bool {
        let mut has = self.tags.iter().map(|t| ability.tags.contains(&t.as_str()));
        match self.matching {
            TagMatch::Any => self.tags.is_empty() || has.any(|h| h),
            TagMatch::All => has.all(|h| h),
            TagMatch::None => !has.any(|h| h),
        }
    }
}

/// The numbers of the abilities that have every word of `text`, in their texts
/// or their tags, and that every one of the `filters` accepts.
pub fn search(text: &str, filters: &[TagFilter]) -> Vec<u16> {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let matches = |ability: &Ability| {
        filters.iter().all(|filter| filter.accepts(ability)) && has_words(ability, &words)
    };
    catalog::numbers()
        .filter(|&number| matches(catalog::get(number)))
        .collect()
}

fn has_words(ability: &Ability, words: &[&str]) -> bool {
    if words.is_empty() {
        return true;
    }
    let text = format!(
        "{} {} {} {} {}",
        ability.name,
        GROUPS[ability.group - 1],
        ability.effect,
        ability.nerf,
        ability.tags.join(" ")
    )
    .to_lowercase();
    words.iter().all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::super::catalog::{numbers, Limit, COUNT};
    use super::*;
    use std::collections::HashSet;

    fn filter(matching: TagMatch, tags: &[&str]) -> TagFilter {
        let tags = tags.iter().map(|t| t.to_string()).collect();
        TagFilter { tags, matching }
    }

    /// Searches with each of the tags as a filter of its own.
    fn found(text: &str, tags: &[&str]) -> Vec<u16> {
        let filters: Vec<_> = tags.iter().map(|&t| filter(TagMatch::Any, &[t])).collect();
        search(text, &filters)
    }

    fn dimension(name: &str) -> &'static [&'static str] {
        DIMENSIONS.iter().find(|(n, _)| *n == name).unwrap().1
    }

    #[test]
    fn every_ability_has_known_tags() {
        assert_eq!(include_str!("tags.txt").lines().count(), COUNT);
        let known: Vec<&str> = DIMENSIONS.iter().flat_map(|d| d.1).copied().collect();
        let unique: HashSet<&str> = known.iter().copied().collect();
        assert_eq!(known.len(), unique.len(), "a tag is in two dimensions");
        for number in numbers() {
            let ability = catalog::get(number);
            let own: HashSet<&str> = ability.tags.iter().copied().collect();
            assert_eq!(own.len(), ability.tags.len(), "{number} repeats a tag");
            assert!(own.is_subset(&unique), "{number}: {own:?}");
            for name in ["Effect", "Trigger", "Target", "Limit", "Playstyle"] {
                let any = dimension(name).iter().any(|tag| own.contains(tag));
                assert!(any, "{number} has no {name}");
            }
        }
    }

    #[test]
    fn every_tag_is_used() {
        for tag in DIMENSIONS.iter().flat_map(|d| d.1) {
            assert!(!found("", &[tag]).is_empty(), "{tag}");
        }
    }

    #[test]
    fn limit_tags_say_what_the_game_does() {
        for number in numbers() {
            let ability = catalog::get(number);
            let tag = match ability.limit {
                Some(Limit::Turn) => "once-per-turn",
                Some(Limit::Key) => "once-per-key",
                Some(Limit::Game) => "once-per-game",
                Some(Limit::KeySpent | Limit::Home) => "recharges",
                None => continue,
            };
            assert!(ability.tags.contains(&tag), "{number} is not {tag}");
        }
    }

    #[test]
    fn searches_by_tags_and_words() {
        assert!(found("", &[]).into_iter().eq(numbers()));
        // Every filter has to accept it.
        let both = found("", &["on-capture", "gain-points"]);
        assert!(both.contains(&171) && !both.contains(&170));
        // Typed tags and words, in any case.
        assert!(found("ON-CAPTURE points", &[]).contains(&171));
        assert_eq!(found("doorstep ambush", &["on-exit"]), [5]);
        assert!(found("doorstep ambush", &["on-bank"]).is_empty());
    }

    #[test]
    fn combines_the_tags_of_a_filter() {
        let has = |number: u16, tag: &str| found("", &[tag]).contains(&number);
        let pair = ["move", "exit-home"];
        let by = |matching| search("", &[filter(matching, &pair)]);
        let expect = |test: fn(bool, bool) -> bool| -> Vec<u16> {
            numbers()
                .filter(|&n| test(has(n, pair[0]), has(n, pair[1])))
                .collect()
        };
        assert_eq!(by(TagMatch::Any), expect(|a, b| a || b));
        assert_eq!(by(TagMatch::All), expect(|a, b| a && b));
        assert_eq!(by(TagMatch::None), expect(|a, b| !a && !b));
        // Ability 1 has both, and 2 has neither.
        assert!(by(TagMatch::All).contains(&1) && by(TagMatch::None).contains(&2));

        // Each filter is combined in its own way.
        let mixed = search(
            "",
            &[
                filter(TagMatch::All, &pair),
                filter(TagMatch::None, &["on-roll", "on-exit"]),
            ],
        );
        assert!(!mixed.contains(&1));
        assert!(mixed.iter().all(|n| by(TagMatch::All).contains(n)));

        for matching in [TagMatch::Any, TagMatch::All, TagMatch::None] {
            assert!(search("", &[filter(matching, &[])])
                .into_iter()
                .eq(numbers()));
        }
    }
}
