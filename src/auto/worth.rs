//! How well a team is doing: all that the automatic players want is here.

use crate::rules::{Outlook, PawnOutlook, Place, LEAST_KEY};

/// What a team has, in squares moved, more or less.
const OUT: f64 = 25.0;
const HALLWAY: f64 = 70.0;
const GOAL: f64 = 30.0;
/// How much of what a foe has counts.
const FOE: f64 = 0.35;
/// Another roll, and another turn.
const ROLL: f64 = 4.0;
const AGAIN: f64 = 8.0;
const WIN: f64 = 1e6;

/// How well a player is doing.
pub fn worth(outlook: &Outlook, me: usize) -> f64 {
    if let Some(winner) = outlook.winner {
        return if winner == me { WIN } else { -WIN };
    }
    let share = |player: usize| if player == me { 1.0 } else { -FOE };
    let pawns = outlook.pawns.iter();
    let mut worth: f64 = pawns
        .map(|pawn| share(pawn.player) * pawn_worth(outlook, pawn))
        .sum();
    for effect in &outlook.effects {
        worth += share(effect.player) * if effect.helps { 3.0 } else { -3.0 };
    }
    worth += outlook.markers.iter().filter(|&&by| by == me).count() as f64;
    // What is left to do in this turn.
    let mut left = outlook.squares_due as f64 + ROLL * outlook.rolls_due as f64;
    if outlook.plays_again {
        left += AGAIN;
    }
    worth + share(outlook.turn) * left
}

/// What a pawn is worth to its team.
fn pawn_worth(outlook: &Outlook, pawn: &PawnOutlook) -> f64 {
    let lap = outlook.lap as f64;
    match pawn.place {
        Place::Home => 0.3 * f64::from(pawn.points),
        Place::Hallway { steps, at_goal } => {
            OUT + lap + HALLWAY + 1.2 * steps as f64 + if at_goal { GOAL } else { 0.0 }
        }
        Place::Track { cell, walked } => {
            // Points and the key are worth more near the gate, where they are
            // soon used: far from it they only give foes a reason to capture.
            let near = walked as f64 / lap.max(1.0);
            let mut worth = OUT + walked as f64;
            worth += f64::from(pawn.points) * (0.3 + near);
            if pawn.has_key {
                // Never less than the points it took.
                let more = f64::from(outlook.key_points - LEAST_KEY);
                worth += 8.0 + 40.0 * near + more * (0.3 + near);
            }
            worth * (1.0 - 0.6 * danger(outlook, pawn, cell))
        }
    }
}

/// How likely it is, more or less, that a foe captures a pawn soon.
fn danger(outlook: &Outlook, pawn: &PawnOutlook, cell: usize) -> f64 {
    if !pawn.exposed {
        return 0.0;
    }
    let foes = outlook.pawns.iter().filter(|p| p.player != pawn.player);
    let chances = foes.map(|foe| match foe.place {
        Place::Track { cell: from, .. } => match outlook.steps(from, cell) {
            1..=6 => 1.0 / 6.0,
            7..=12 => 1.0 / 36.0,
            _ => 0.0,
        },
        _ => 0.0,
    });
    chances.sum::<f64>().min(0.8)
}

#[cfg(test)]
mod tests;
