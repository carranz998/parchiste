//! What anybody can see of a match, to judge who is doing well.
//!
//! It says how things are, not how good that is: see [`crate::auto`].

use super::effects::Kind;
use super::model::{Stage, Who};
use super::Match;

/// A match at some moment.
#[derive(Clone, Debug)]
pub struct Outlook {
    pub winner: Option<usize>,
    /// The player whose turn it is.
    pub turn: usize,
    /// Every pawn, by player.
    pub pawns: Vec<PawnOutlook>,
    pub effects: Vec<EffectOutlook>,
    /// The player of each marker on the board.
    pub markers: Vec<usize>,
    /// Squares still to move in this turn: with the roll in hand, what is left of
    /// others, and the bonuses.
    pub squares_due: u64,
    /// Rolls still to make in this turn, but for the first.
    pub rolls_due: usize,
    /// true if the player plays again after this turn.
    pub plays_again: bool,
    /// Steps from the start of a pawn to its gate.
    pub lap: usize,
    /// Squares of the track.
    pub ring: usize,
    /// What the key costs on this board.
    pub key_points: u32,
}

#[derive(Clone, Debug)]
pub struct PawnOutlook {
    pub player: usize,
    pub points: u32,
    pub has_key: bool,
    /// true if a foe that gets to its square can capture it.
    pub exposed: bool,
    pub place: Place,
}

#[derive(Clone, Copy, Debug)]
pub enum Place {
    Home,
    /// `cell` is its square along the ring, and `walked` the steps from its start,
    /// without those it still has to repeat.
    Track {
        cell: usize,
        walked: usize,
    },
    /// `steps` are those from the gate.
    Hallway {
        steps: usize,
        at_goal: bool,
    },
}

/// Something that an ability did to a pawn or a team, for some time.
#[derive(Clone, Debug)]
pub struct EffectOutlook {
    pub player: usize,
    /// true if it is good for them.
    pub helps: bool,
}

impl Outlook {
    /// Steps from a square of the track to another, in the direction of play.
    pub fn steps(&self, from: usize, to: usize) -> usize {
        (to + self.ring - from) % self.ring
    }
}

impl Match {
    pub fn outlook(&self) -> Outlook {
        let effects = self.effects.iter().filter(|e| self.is_active(e));
        let bonuses = self.now.bonuses.iter().map(|b| u64::from(b.n));
        let rests = self.now.rests.iter().map(|r| u64::from(r.0));
        let (in_hand, roll) = match self.stage {
            Stage::Spend { value, .. } => (u64::from(value), false),
            Stage::Roll => (0, self.now.memory.rolls > 0),
            _ => (0, false),
        };
        Outlook {
            winner: self.has_won().then_some(self.turn),
            turn: self.turn,
            pawns: self.all_pawns().map(|who| self.pawn_outlook(who)).collect(),
            effects: effects
                .map(|e| EffectOutlook {
                    player: e.who.0,
                    helps: matches!(e.kind, Kind::Shield | Kind::Wall),
                })
                .collect(),
            markers: self.tokens.iter().map(|t| t.by.0).collect(),
            squares_due: in_hand + bonuses.sum::<u64>() + rests.sum::<u64>(),
            rolls_due: self.now.extra.len() + usize::from(self.now.encore) + usize::from(roll),
            plays_again: self.now.memory.again,
            lap: self.board.entry_steps(),
            ring: self.ring(),
            key_points: self.key_points(),
        }
    }

    fn pawn_outlook(&self, who: Who) -> PawnOutlook {
        let pawn = self.pawn(who);
        let lap = self.board.entry_steps();
        PawnOutlook {
            player: who.0,
            points: pawn.points,
            has_key: pawn.has_key,
            exposed: self.can_be_captured(who),
            place: match (pawn.progress, self.cell(who)) {
                (None, _) => Place::Home,
                (Some(progress), Some(cell)) => Place::Track {
                    cell,
                    // Behind its start it has more to walk, not less.
                    walked: progress.saturating_sub(pawn.behind as usize * self.ring()),
                },
                (Some(progress), None) => Place::Hallway {
                    steps: progress - lap,
                    at_goal: self.at_goal(who),
                },
            },
        }
    }

    fn can_be_captured(&self, who: Who) -> bool {
        let Some(cell) = self.cell(who) else {
            return false;
        };
        // The carrier is in danger anywhere.
        let hidden = !self.has_key(who) && (self.is_safe(cell) || self.in_barrier(who));
        !hidden && !self.under(Kind::Shield, who)
    }
}
