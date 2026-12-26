//! The automatic players: teams that nobody plays by hand.
//!
//! One tries everything it can do on a copy of the match, with dice of its own,
//! and does what leaves its team best, by [`Match::worth`]. It knows no
//! ability by name: it only sees what comes of using it. It never sees a die
//! before it is rolled.

use super::*;

/// How many times it tries something that rolls dice, to see how it goes.
const TRIES: u32 = 4;
/// The most answers it tries for a question, and for one inside another.
const ANSWERS: usize = 40;
const INNER_ANSWERS: usize = 6;
/// The most questions it follows while trying something.
const QUESTIONS: usize = 8;
/// What something free has to improve to be worth doing.
const MARGIN: f64 = 0.5;
/// After this many choices in one turn it uses no more abilities, so it can
/// never go on for ever.
const PATIENCE: u32 = 30;

/// What a team has, in squares moved, more or less.
const OUT: f64 = 25.0;
const HALLWAY: f64 = 70.0;
const GOAL: f64 = 30.0;
/// How much of what a foe has counts.
const FOE: f64 = 0.35;
const WIN: f64 = 1e6;

impl Match {
    pub fn is_automatic(&self, player: usize) -> bool {
        self.automatic.contains(&player)
    }

    /// Who has to do something: answer, pick an ability or play.
    pub fn to_act(&self) -> usize {
        match self.asking() {
            Some(ask) => ask.player,
            None if self.stage == Stage::Draft => self.draft.player(),
            None => self.turn,
        }
    }

    /// Picks the abilities and answers the questions of the automatic players,
    /// until somebody else has to do something.
    pub fn auto_reply(&mut self, die: Die) {
        while self.is_automatic(self.to_act()) {
            if self.asking().is_some() {
                let choice = self.best_answer(ANSWERS, die);
                self.answer(choice, die);
            } else if self.is_spare_pick() {
                self.skip_pick(die);
            } else if self.stage == Stage::Draft {
                let free = self.unpicked();
                let kits = &self.kits[self.draft.player()];
                let pawn = kits.iter().position(Vec::is_empty).unwrap_or(0);
                self.pick_ability(pawn, free[lot(free.len(), die)], die);
            } else {
                return;
            }
        }
    }

    /// Does one thing for the player whose turn it is: a roll, an action or the
    /// end of the turn. Does nothing while something has to be picked or
    /// answered, or once the game is over.
    pub fn auto_act(&mut self, die: Die) {
        if self.paused.is_some() || matches!(self.stage, Stage::Draft | Stage::Over) {
            return;
        }
        self.memory.choices += 1;
        let patient = self.memory.choices <= PATIENCE;
        if patient {
            let enough = self.worth(self.turn) + MARGIN;
            if let Some((action, worth)) = self.best_action(self.extras(), die) {
                if worth > enough {
                    return self.act(action, die);
                }
            }
        }
        match self.stage {
            Stage::Roll => {
                let value = die();
                self.roll(value, die);
            }
            Stage::Spend { .. } => {
                let mut options = self.options();
                if !patient {
                    options.retain(|o| o.is_plain());
                }
                if self.can_continue() {
                    options.push(Action::Continue);
                }
                if let Some((action, _)) = self.best_action(options, die) {
                    self.act(action, die);
                }
            }
            _ => self.act(Action::Continue, die),
        }
    }

    /// The action that leaves the player whose turn it is best, and how well.
    fn best_action(&self, actions: Vec<Action>, die: Die) -> Option<(Action, f64)> {
        let me = self.turn;
        let mut best: Option<(Action, f64)> = None;
        for action in actions {
            let worth = self.outcome(me, die, |game, die| game.act(action, die));
            if best.is_none_or(|(_, most)| worth > most) {
                best = Some((action, worth));
            }
        }
        best
    }

    /// The best of some answers to the question there is, by its place.
    fn best_answer(&self, most: usize, die: Die) -> usize {
        let Some(ask) = self.asking() else { return 0 };
        let count = ask.choices.len();
        // Too many abilities to try, and most would show nothing yet.
        if count > most && ask.choices[0].ability.is_some() {
            return lot(count, die);
        }
        // Of too many squares, some evenly spread.
        let step = count.div_ceil(most);
        let first = if step > 1 { lot(step, die) } else { 0 };
        let mut best = (first, f64::NEG_INFINITY);
        for choice in (first..count).step_by(step) {
            let worth = if most == ANSWERS {
                self.outcome(ask.player, die, |game, die| game.answer(choice, die))
            } else {
                let mut game = self.clone();
                game.answer(choice, die);
                game.worth(ask.player)
            };
            if worth > best.1 {
                best = (choice, worth);
            }
        }
        best.0
    }

    /// How well a player is after something, on average if it rolls dice.
    fn outcome(&self, me: usize, die: Die, what: impl Fn(&mut Match, Die)) -> f64 {
        let mut total = 0.0;
        for tries in 1..=TRIES {
            let mut rolled = false;
            let mut die = || {
                rolled = true;
                die()
            };
            let mut game = self.clone();
            what(&mut game, &mut die);
            for _ in 0..QUESTIONS {
                let Some(ask) = game.asking() else { break };
                let choice = if ask.player == me {
                    game.best_answer(INNER_ANSWERS, &mut die)
                } else {
                    // Nobody knows what another player will say.
                    lot(ask.choices.len(), &mut die)
                };
                game.answer(choice, &mut die);
            }
            total += game.worth(me);
            if tries == 1 && !rolled {
                // It always goes the same way.
                return total;
            }
        }
        total / f64::from(TRIES)
    }

    /// How well a player is doing.
    fn worth(&self, me: usize) -> f64 {
        if self.has_won() {
            return if self.turn == me { WIN } else { -WIN };
        }
        let cells: Vec<(Who, usize)> = self
            .all_pawns()
            .filter_map(|w| Some((w, self.cell(w)?)))
            .collect();
        let share = |player: usize| if player == me { 1.0 } else { -FOE };
        let mut worth: f64 = self
            .all_pawns()
            .map(|who| share(who.0) * self.pawn_worth(who, &cells))
            .sum();
        for effect in self.effects.iter().filter(|e| self.is_active(e)) {
            let good = match effect.kind {
                Kind::Shield
                | Kind::AnyExit
                | Kind::Wall
                | Kind::Through
                | Kind::Closed
                | Kind::Strong
                | Kind::Rally => 3.0,
                _ => -3.0,
            };
            worth += share(effect.who.0) * good;
        }
        for (player, &skips) in self.skips.iter().enumerate() {
            worth -= share(player) * 6.0 * f64::from(skips);
        }
        for &player in &self.extra_turns {
            worth += share(player) * 6.0;
        }
        worth += self.tokens.iter().filter(|t| t.by.0 == me).count() as f64;
        // What is left to do in this turn.
        let mut left = f64::from(self.bonuses.iter().map(|b| b.n).sum::<u32>());
        left += self.rests.iter().map(|r| f64::from(r.0)).sum::<f64>();
        left += 4.0 * (self.extra.len() + usize::from(self.encore)) as f64;
        left += match self.stage {
            Stage::Spend { value, .. } => f64::from(value),
            Stage::Roll if self.memory.rolls > 0 => 4.0,
            _ => 0.0,
        };
        worth + share(self.turn) * left
    }

    /// What a pawn is worth to its team. `cells` are the pawns on the track.
    fn pawn_worth(&self, who: Who, cells: &[(Who, usize)]) -> f64 {
        let pawn = self.pawn(who);
        let lap = self.board.entry_steps();
        let Some(progress) = pawn.progress else {
            return 0.3 * f64::from(pawn.points);
        };
        if progress > lap {
            let inside = OUT + lap as f64 + HALLWAY + 1.2 * (progress - lap) as f64;
            return inside + if self.at_goal(who) { GOAL } else { 0.0 };
        }
        // Behind its start it has more to walk, not less.
        let progress = progress.saturating_sub(pawn.behind as usize * self.ring());
        // Points and the key are worth more near the gate, where they are soon
        // used: far from it they only give foes a reason to capture.
        let near = progress as f64 / lap.max(1) as f64;
        let mut worth = OUT + progress as f64;
        worth += f64::from(pawn.points) * (0.3 + near);
        if pawn.has_key {
            worth += 8.0 + 40.0 * near;
        }
        worth * (1.0 - 0.6 * self.danger(who, cells))
    }

    /// How likely it is, more or less, that a foe captures a pawn soon.
    fn danger(&self, who: Who, cells: &[(Who, usize)]) -> f64 {
        let Some(cell) = self.cell(who) else {
            return 0.0;
        };
        // The carrier is in danger anywhere.
        let hidden = !self.has_key(who) && (self.is_safe(cell) || self.in_barrier(who));
        if hidden || self.under(Kind::Shield, who) {
            return 0.0;
        }
        let foes = cells.iter().filter(|(foe, _)| foe.0 != who.0);
        let chances = foes.map(|&(_, from)| match self.dist(from, cell) {
            1..=6 => 1.0 / 6.0,
            7..=12 => 1.0 / 36.0,
            _ => 0.0,
        });
        chances.sum::<f64>().min(0.8)
    }
}

/// A number below `n`, from many dice: `n` can be more than their sides.
fn lot(n: usize, die: Die) -> usize {
    let mix = |seed: u64, roll: u32| seed.wrapping_mul(31).wrapping_add(u64::from(roll));
    let seed = (0..12).fold(7, |seed, _| mix(seed, die()));
    (seed % n.max(1) as u64) as usize
}
