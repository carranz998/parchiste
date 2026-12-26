//! What every ability is called and does, as the players read it.
//!
//! The list is a text file, one ability per line, numbered from 1 by its place:
//! its group, its name, its effect and its limits. How often an ability works
//! is read from its limits, so that the text and the game never disagree. The
//! line of a deleted ability is left empty, so that the others keep their number.

use std::sync::OnceLock;

/// The highest number of an ability. Some below it were deleted: see [`numbers`].
pub const COUNT: usize = 1009;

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

/// Abilities used before a roll: with one of them, the dice waits for the
/// player.
pub const BEFORE_ROLL: [u16; 7] = [128, 129, 136, 142, 143, 595, 873];

/// When an ability that was used works again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Limit {
    /// When its player's next turn starts.
    Turn,
    /// When its team builds a key.
    Key,
    /// When its team spends or loses a key.
    KeySpent,
    /// When its pawn is sent home.
    Home,
    /// Never.
    Game,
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
}

fn limit_of(nerf: &str) -> Option<Limit> {
    let nerf = nerf.to_lowercase();
    if nerf.contains("recharging each time it is sent home") {
        Some(Limit::Home)
    } else if nerf.contains("each time your team spends a key") {
        Some(Limit::KeySpent)
    } else if nerf.contains("once per turn") {
        Some(Limit::Turn)
    } else if nerf.contains("once per key") {
        Some(Limit::Key)
    } else if nerf.contains("once per game") || nerf.contains("first time it is captured each game")
    {
        Some(Limit::Game)
    } else {
        None
    }
}

/// Every ability; number n is at n - 1. The deleted ones have no name.
pub fn all() -> &'static [Ability] {
    static ALL: OnceLock<Vec<Ability>> = OnceLock::new();
    ALL.get_or_init(|| {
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

/// An ability by its number, from 1 to [`COUNT`].
pub fn get(number: u16) -> &'static Ability {
    &all()[usize::from(number) - 1]
}
