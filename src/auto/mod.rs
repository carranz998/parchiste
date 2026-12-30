//! The automatic players: teams that nobody plays by hand.
//!
//! One tries everything it can do on a copy of the match, with dice of its own,
//! and does what leaves its team best, by [`worth()`]. It knows no ability by name:
//! it only sees what comes of using it. It never sees a die before it is rolled.
//!
//! It plays as a person does, with what [`crate::rules`] lets anybody do, and
//! judges a match by its [`Outlook`](crate::rules::Outlook).

mod worth;

#[cfg(test)]
mod tests;

use crate::rules::{Action, Die, Match, Stage};

use worth::worth;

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

/// Picks the abilities and answers the questions of the automatic players,
/// until somebody else has to do something.
pub fn reply(game: &mut Match, die: Die) {
    while game.is_automatic(game.to_act()) {
        if game.asking().is_some() {
            let choice = best_answer(game, ANSWERS, die);
            game.answer(choice, die);
        } else if game.is_spare_pick() {
            game.skip_pick(die);
        } else if game.stage == Stage::Draft {
            let free = game.unpicked();
            let player = game.draft.player();
            let without = |&pawn: &usize| game.kit((player, pawn)).is_empty();
            let pawn = (0..game.pawn_count()).find(without).unwrap_or(0);
            game.pick_ability(pawn, free[lot(free.len(), die)], die);
        } else {
            return;
        }
    }
}

/// Does one thing for the player whose turn it is: a roll, an action or the
/// end of the turn. Does nothing while something has to be picked or
/// answered, or once the game is over.
pub fn act(game: &mut Match, die: Die) {
    if game.asking().is_some() || matches!(game.stage, Stage::Draft | Stage::Over) {
        return;
    }
    let patient = game.count_choice() <= PATIENCE;
    if patient {
        let enough = worth(&game.outlook(), game.turn) + MARGIN;
        if let Some((action, value)) = best_action(game, game.extras(), die) {
            if value > enough {
                return game.act(action, die);
            }
        }
    }
    match game.stage {
        Stage::Roll => {
            let value = die();
            game.roll(value, die);
        }
        Stage::Spend { .. } => {
            let mut options = game.options();
            if !patient {
                options.retain(|o| o.is_plain());
            }
            if game.can_continue() {
                options.push(Action::Continue);
            }
            if let Some((action, _)) = best_action(game, options, die) {
                game.act(action, die);
            }
        }
        _ => game.act(Action::Continue, die),
    }
}

/// The action that leaves the player whose turn it is best, and how well.
fn best_action(game: &Match, actions: Vec<Action>, die: Die) -> Option<(Action, f64)> {
    let me = game.turn;
    let mut best: Option<(Action, f64)> = None;
    for action in actions {
        let value = outcome(game, me, die, |game, die| game.act(action, die));
        if best.is_none_or(|(_, most)| value > most) {
            best = Some((action, value));
        }
    }
    best
}

/// The best of some answers to the question there is, by its place.
fn best_answer(game: &Match, most: usize, die: Die) -> usize {
    let Some(ask) = game.asking() else { return 0 };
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
        let value = if most == ANSWERS {
            outcome(game, ask.player, die, |game, die| game.answer(choice, die))
        } else {
            let mut copy = game.clone();
            copy.answer(choice, die);
            worth(&copy.outlook(), ask.player)
        };
        if value > best.1 {
            best = (choice, value);
        }
    }
    best.0
}

/// How well a player is after something, on average if it rolls dice.
fn outcome(game: &Match, me: usize, die: Die, what: impl Fn(&mut Match, Die)) -> f64 {
    let mut total = 0.0;
    for tries in 1..=TRIES {
        let mut rolled = false;
        let mut die = || {
            rolled = true;
            die()
        };
        let mut copy = game.clone();
        what(&mut copy, &mut die);
        for _ in 0..QUESTIONS {
            let Some(ask) = copy.asking() else { break };
            let choice = if ask.player == me {
                best_answer(&copy, INNER_ANSWERS, &mut die)
            } else {
                // Nobody knows what another player will say.
                lot(ask.choices.len(), &mut die)
            };
            copy.answer(choice, &mut die);
        }
        total += worth(&copy.outlook(), me);
        if tries == 1 && !rolled {
            // It always goes the same way.
            return total;
        }
    }
    total / f64::from(TRIES)
}

/// A number below `n`, from many dice: `n` can be more than their sides.
fn lot(n: usize, die: Die) -> usize {
    let mix = |seed: u64, roll: u32| seed.wrapping_mul(31).wrapping_add(u64::from(roll));
    let seed = (0..12).fold(7, |seed, _| mix(seed, die()));
    (seed % n.max(1) as u64) as usize
}
