//! What the tests of several modules need: dice that repeat, boards, and a player
//! that does anything.

use crate::board::Board;
use crate::config::BoardConfig;

use super::{catalog, AbilityRef, Action, Match, Stage};

/// Pawns of a player in the tests, unless they say otherwise.
pub const PAWN_COUNT: usize = 4;

impl Match {
    /// The square of the track a pawn is on, if it is on the track.
    pub(super) fn on_track(&self, player: usize, pawn: usize) -> Option<usize> {
        self.cell((player, pawn))
    }
}

/// A fixed sequence (xorshift), so a failure repeats.
pub struct Luck(u64);

impl Luck {
    pub fn new(seed: u64) -> Self {
        Self(0x9e37_79b9_7f4a_7c15 ^ (seed.wrapping_add(1)).wrapping_mul(0xd134_2543_de82_ef95))
    }

    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 33) as usize % n
    }

    pub fn die(&mut self) -> u32 {
        self.below(6) as u32 + 1
    }
}

/// The ability with this name.
pub fn ability(name: &str) -> AbilityRef {
    AbilityRef::find(name).unwrap_or_else(|| panic!("there is no ability {name:?}"))
}

pub fn abilities(names: &[&str]) -> Vec<AbilityRef> {
    names.iter().map(|name| ability(name)).collect()
}

/// One of the abilities, at random.
pub fn any_ability(luck: &mut Luck) -> AbilityRef {
    let all: Vec<AbilityRef> = catalog::all().collect();
    all[luck.below(all.len())]
}

pub fn board(players: usize) -> Board {
    board_for(players as u32, PAWN_COUNT as u32)
}

/// A board for teams of `pawns`.
pub fn board_for(players: u32, pawns: u32) -> Board {
    let config = BoardConfig {
        player_count: players,
        pawn_count: pawns,
        ..BoardConfig::default()
    };
    Board::build(&config).unwrap()
}

/// Does one thing at random. false if the game is over.
pub fn step(g: &mut Match, luck: &mut Luck, die: &mut Luck) -> bool {
    let mut roll = || die.die();
    if let Some(ask) = g.asking() {
        assert!(!ask.choices.is_empty());
        let choice = luck.below(ask.choices.len().min(60));
        g.answer(choice, &mut roll);
        return true;
    }
    let extras = g.extras();
    match g.stage {
        Stage::Over => return false,
        Stage::Draft => unreachable!(),
        Stage::Roll if extras.is_empty() || luck.below(3) > 0 => {
            let value = roll();
            g.roll(value, &mut roll);
        }
        _ => {
            let mut choices = g.options();
            choices.extend(extras);
            if g.can_continue() {
                choices.push(Action::Continue);
            }
            assert!(
                !choices.is_empty(),
                "nothing to do {:?} {:?}",
                g.stage,
                g.abilities.kits()
            );
            g.act(choices[luck.below(choices.len())], &mut roll);
        }
    }
    true
}
