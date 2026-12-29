//! What every ability is called and does, as the players read it.
//!
//! The list is a text file, one ability per line, numbered from 1 by its place:
//! its group, its name, its effect and its limits. How often an ability works
//! is read from its limits, so that the text and the game never disagree. The
//! line of a deleted ability is left empty, so that the others keep their number.
//! What each one changes in the match is in [`super::changes`].

use std::collections::HashMap;
use std::sync::OnceLock;

use super::changes::{Change, Parts, Power, Rule, ABILITIES};
use super::prices::{Price, PRICES};

/// The highest number of an ability. Some below it were deleted: see [`numbers`].
pub const COUNT: usize = 1004;

/// The groups they are sorted in, numbered from 1.
pub const GROUPS: [&str; 25] = [
    "Leaving Home",
    "Moving on the Main Track",
    "Rolls, Sixes and Actions",
    "Acting on Foes' Turns",
    "Capturing",
    "Capture and Home Bonuses",
    "Getting Captured",
    "Safe Squares",
    "Barriers",
    "Banking Points",
    "The Cap and Forging the Key",
    "One Key per Team",
    "Donating and Handing Over",
    "The Exposed Carrier",
    "Destroyed Keys",
    "Passing: Cost and Timing",
    "Passing: Range and Target",
    "Duels",
    "Intercepting Foe Passes",
    "The Hallway Gate",
    "The Hallway and Reaching Home",
    "Points and Loaded Pawns",
    "Position, Company and Timing",
    "Board Markers",
    "Setup, the Draft and Abilities",
];

/// When an ability that was used works again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Limit {
    /// When its player's next turn starts.
    Turn,
    /// When its team builds a key.
    Key,
    /// When its team spends or loses a key.
    KeySpent,
}

#[derive(Clone, Debug)]
pub struct Ability {
    /// From 1, in [`GROUPS`].
    pub group: usize,
    pub name: &'static str,
    pub effect: &'static str,
    /// Its limits and costs, or empty.
    pub nerf: &'static str,
    pub limit: Option<Limit>,
    /// What it can be searched by, from [`super::tags::DIMENSIONS`].
    pub tags: Vec<&'static str>,
    /// What its pawn pays for it, if it does.
    pub price: Option<Price>,
    /// What it does.
    pub parts: Parts,
}

fn limit_of(nerf: &str) -> Option<Limit> {
    let nerf = nerf.to_lowercase();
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

/// Every ability; number n is at n - 1. The deleted ones have no name.
pub fn all() -> &'static [Ability] {
    static ALL: OnceLock<Vec<Ability>> = OnceLock::new();
    ALL.get_or_init(|| {
        let parts: HashMap<_, _> = ABILITIES.iter().copied().collect();
        let prices: HashMap<_, _> = PRICES.iter().copied().collect();
        let parse = |(line, tags): (&'static str, &'static str)| {
            let mut fields = line.split('|');
            let mut next = || fields.next().unwrap_or_default();
            let (group, name, effect, nerf) = (next(), next(), next(), next());
            Ability {
                group: group.parse().unwrap_or(1),
                name,
                effect,
                nerf,
                limit: limit_of(nerf),
                tags: tags.split(' ').collect(),
                price: prices.get(name).copied(),
                parts: parts.get(name).copied().unwrap_or_default(),
            }
        };
        let tags = include_str!("tags.txt").lines();
        include_str!("abilities.txt")
            .lines()
            .zip(tags)
            .map(parse)
            .collect()
    })
}

/// The numbers of the abilities there are, in order.
pub fn numbers() -> impl Iterator<Item = u16> {
    (1..)
        .zip(all())
        .filter(|(_, ability)| !ability.name.is_empty())
        .map(|(number, _)| number)
}

/// true if there is an ability with this number.
pub fn exists(number: u16) -> bool {
    (1..=COUNT).contains(&usize::from(number)) && !get(number).name.is_empty()
}

/// How an ability changes a rule, if it does. Number 0 is no ability.
pub(super) fn change(number: u16, rule: Rule) -> Option<&'static Change> {
    let place = usize::from(number).checked_sub(1)?;
    all()[place].parts.changes.iter().find(|c| c.rule == rule)
}

/// What a player can start with an ability. Number 0 is no ability.
pub(super) fn power(number: u16) -> Option<Power> {
    let place = usize::from(number).checked_sub(1)?;
    all()[place].parts.power
}

/// An ability by its number, from 1 to [`COUNT`].
pub fn get(number: u16) -> &'static Ability {
    &all()[usize::from(number) - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every ability does something, and nothing is written for one that does
    /// not exist.
    #[test]
    fn every_ability_has_its_parts() {
        let names: Vec<&str> = numbers().map(|n| get(n).name).collect();
        let parts: Vec<&str> = ABILITIES.iter().map(|a| a.0).collect();
        assert_eq!(names, parts);
        for (name, parts) in ABILITIES {
            let does = !parts.changes.is_empty() || parts.power.is_some();
            assert!(does, "{name} does nothing");
        }
        for (name, _) in PRICES {
            assert!(
                names.contains(name),
                "{name} has a price and does not exist"
            );
        }
    }
}
