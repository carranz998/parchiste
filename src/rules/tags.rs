//! The tags the abilities are searched by.
//!
//! Each tag belongs to one dimension.

use super::catalog::{self, Ability, AbilityRef};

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
            "reach-home",
            "extra-roll",
            "reroll",
            "modify-roll",
            "bonus-move",
            "gain-points",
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
        ],
    ),
    (
        "Location",
        &[
            "start-cell",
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

/// The abilities that have every word of `text`, in their texts
/// or their tags, and that every one of the `filters` accepts.
pub fn search(text: &str, filters: &[TagFilter]) -> Vec<AbilityRef> {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let matches = |ability: AbilityRef| {
        filters.iter().all(|filter| filter.accepts(&ability)) && has_words(ability, &words)
    };
    catalog::all().filter(|&ability| matches(ability)).collect()
}

fn has_words(ability: AbilityRef, words: &[&str]) -> bool {
    if words.is_empty() {
        return true;
    }
    let text = format!(
        "{} {} {} {} {}",
        ability.name,
        ability.group(),
        ability.effect,
        ability.nerf,
        ability.tags.join(" ")
    )
    .to_lowercase();
    words.iter().all(|word| text.contains(word))
}

#[cfg(test)]
mod tests;
