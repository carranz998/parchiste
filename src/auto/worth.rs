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
mod tests {
    use super::*;

    fn on_track(player: usize, cell: usize, walked: usize) -> PawnOutlook {
        PawnOutlook {
            player,
            points: 0,
            has_key: false,
            exposed: true,
            place: Place::Track { cell, walked },
        }
    }

    /// A match of two players, with nothing else to do in the turn.
    fn with(pawns: Vec<PawnOutlook>) -> Outlook {
        Outlook {
            winner: None,
            turn: 0,
            pawns,
            effects: Vec::new(),
            markers: Vec::new(),
            squares_due: 0,
            rolls_due: 0,
            plays_again: false,
            lap: 34,
            ring: 34,
            key_points: LEAST_KEY,
        }
    }

    #[test]
    fn winning_is_worth_more_than_anything() {
        let mut won = with(Vec::new());
        won.winner = Some(0);
        let far = with(vec![on_track(0, 30, 30); 8]);
        assert!(worth(&won, 0) > worth(&far, 0));
        assert!(worth(&won, 1) < -worth(&far, 0));
    }

    #[test]
    fn a_foe_close_behind_is_a_danger_unless_the_pawn_is_covered() {
        let with_foe = |cell, exposed| {
            let mut pawn = on_track(0, 2, 20);
            pawn.exposed = exposed;
            // So that only the first pawn can be in danger.
            let mut foe = on_track(1, cell, 10);
            foe.exposed = false;
            worth(&with(vec![pawn, foe]), 0)
        };
        // The ring goes on from square 33 to 0.
        let (behind, ahead) = (32, 6);
        assert!(with_foe(behind, true) < with_foe(ahead, true));
        assert_eq!(with_foe(behind, false), with_foe(ahead, false));
    }

    #[test]
    fn the_key_is_worth_more_near_the_gate() {
        let gain = |walked| {
            let pawn = on_track(0, 0, walked);
            let mut carrier = pawn.clone();
            carrier.has_key = true;
            worth(&with(vec![carrier]), 0) - worth(&with(vec![pawn]), 0)
        };
        assert!(gain(30) > gain(3));
    }
}
