//! Every ability of the match, known by its name.
//!
//! Its name is all that identifies an ability: in the rules, in a saved match
//! and in the apps. Each one is written in [`super::abilities`].

use std::cmp::Ordering;
use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::abilities::GROUPS;
use super::changes::{Change, Parts, Power, Rule};
use super::prices::Price;

/// When an ability that was used works again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limit {
    /// When its player's next turn starts.
    Turn,
    /// When its team builds a key.
    Key,
    /// When its team spends or loses a key.
    KeySpent,
}

/// Abilities about the same part of the rules.
pub(super) struct Group {
    pub(super) name: &'static str,
    pub(super) abilities: &'static [Ability],
}

#[derive(Debug)]
pub struct Ability {
    /// What identifies it: no other ability has it.
    pub name: &'static str,
    pub effect: &'static str,
    /// Its limits and costs, or empty. How often it works is read from here: see
    /// [`Ability::limit`].
    pub nerf: &'static str,
    /// What it can be searched by, from [`super::tags::DIMENSIONS`].
    pub tags: &'static [&'static str],
    /// What its pawn pays for it, if it does.
    pub price: Option<Price>,
    /// What it does.
    pub parts: Parts,
}

impl Ability {
    /// How often it works, as its text says, so that the text and the game never
    /// disagree.
    pub fn limit(&self) -> Option<Limit> {
        let nerf = self.nerf.to_lowercase();
        if nerf.contains("each time your team spends a key") {
            Some(Limit::KeySpent)
        } else if nerf.contains("once per turn") {
            Some(Limit::Turn)
        } else if nerf.contains("once per key") {
            Some(Limit::Key)
        } else {
            None
        }
    }
}

/// One of the abilities there are, by its name: two are the same if their names
/// are, and it is saved as its name. It gives the rest of the [`Ability`] too.
#[derive(Clone, Copy)]
pub struct AbilityRef {
    ability: &'static Ability,
    group: &'static str,
}

impl AbilityRef {
    /// The ability with this name, if there is one.
    pub fn find(name: &str) -> Option<Self> {
        all().find(|ability| ability.name == name)
    }

    pub fn name(self) -> &'static str {
        self.ability.name
    }

    /// The part of the rules it changes.
    pub fn group(self) -> &'static str {
        self.group
    }

    /// How it changes a rule, if it does.
    pub(super) fn change(self, rule: Rule) -> Option<&'static Change> {
        self.ability.parts.changes.iter().find(|c| c.rule == rule)
    }

    /// What a player can start with it.
    pub(super) fn power(self) -> Option<Power> {
        self.ability.parts.power
    }
}

/// Every ability, in the order the players see them.
pub fn all() -> impl Iterator<Item = AbilityRef> {
    GROUPS.iter().flat_map(|group| {
        let refer = |ability| AbilityRef {
            ability,
            group: group.name,
        };
        group.abilities.iter().map(refer)
    })
}

impl Deref for AbilityRef {
    type Target = Ability;

    fn deref(&self) -> &Ability {
        self.ability
    }
}

impl PartialEq for AbilityRef {
    fn eq(&self, other: &Self) -> bool {
        self.ability.name == other.ability.name
    }
}

impl Eq for AbilityRef {}

impl PartialOrd for AbilityRef {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AbilityRef {
    fn cmp(&self, other: &Self) -> Ordering {
        self.ability.name.cmp(other.ability.name)
    }
}

impl fmt::Debug for AbilityRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.name(), f)
    }
}

impl Serialize for AbilityRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for AbilityRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        let unknown = || serde::de::Error::custom(format!("there is no ability {name:?}"));
        Self::find(&name).ok_or_else(unknown)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn no_two_abilities_or_groups_share_a_name() {
        let mut names = HashSet::new();
        assert!(
            all().all(|ability| names.insert(ability.name())),
            "{names:?}"
        );
        let mut groups = HashSet::new();
        assert!(GROUPS.iter().all(|g| groups.insert(g.name)), "{groups:?}");
    }

    #[test]
    fn every_ability_can_be_read_and_does_something() {
        for ability in all() {
            let texts = [ability.name, ability.effect, ability.group()];
            assert!(texts.iter().all(|t| !t.trim().is_empty()), "{ability:?}");
            let does = !ability.parts.changes.is_empty() || ability.parts.power.is_some();
            assert!(does, "{ability:?} does nothing");
        }
    }
}
