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

/// The numbers of the abilities that have every word of `text`, in their texts
/// or their tags, and at least one of the `tags` of each dimension that has
/// any.
pub fn search(text: &str, tags: &[String]) -> Vec<u16> {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let wanted: Vec<Vec<&str>> = DIMENSIONS
        .iter()
        .map(|(_, all)| {
            let chosen = |tag: &&str| tags.iter().any(|t| t == tag);
            all.iter().copied().filter(chosen).collect()
        })
        .filter(|chosen: &Vec<&str>| !chosen.is_empty())
        .collect();
    let matches = |ability: &Ability| {
        wanted
            .iter()
            .all(|any| any.iter().any(|tag| ability.tags.contains(tag)))
            && has_words(ability, &words)
    };
    (1..)
        .zip(catalog::all())
        .filter(|(_, ability)| matches(ability))
        .map(|(number, _)| number)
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
    use super::super::catalog::{Limit, COUNT};
    use super::*;
    use std::collections::HashSet;

    fn found(text: &str, tags: &[&str]) -> Vec<u16> {
        let tags: Vec<String> = tags.iter().map(|t| t.to_string()).collect();
        search(text, &tags)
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
        for (number, ability) in (1..).zip(catalog::all()) {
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
        for (number, ability) in (1..).zip(catalog::all()) {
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
        assert_eq!(found("", &[]).len(), COUNT);
        // Any tag of a dimension, but all the dimensions.
        let turn = found("", &["once-per-turn"]).len();
        let key = found("", &["once-per-key"]).len();
        assert_eq!(
            found("", &["once-per-turn", "once-per-key"]).len(),
            turn + key
        );
        let both = found("", &["on-capture", "gain-points"]);
        assert!(both.contains(&171) && !both.contains(&170));
        // Typed tags and words, in any case.
        assert!(found("ON-CAPTURE points", &[]).contains(&171));
        assert_eq!(found("doorstep ambush", &["on-exit"]), [5]);
        assert!(found("doorstep ambush", &["on-bank"]).is_empty());
    }
}
