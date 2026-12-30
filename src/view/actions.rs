//! What the player can do, as buttons with their labels.

use crate::rules::{catalog, Action, Match, Stage};

use super::action_ids::{action_id, FIRST_ANSWER};
use super::records::ActionView;
use super::svg::CELL_SIZE;

/// The buttons to show.
pub fn actions_of(state: &Match) -> Vec<ActionView> {
    if let Some(ask) = state.asking() {
        // Squares are clicked on the board, and abilities have their screen.
        let numbered = (FIRST_ANSWER..).zip(&ask.choices);
        let shown = numbered.filter(|(_, c)| c.cell.is_none() && c.ability.is_none());
        let view = |(id, choice): (u32, &crate::rules::Choice)| ActionView {
            id,
            label: choice.label.clone(),
        };
        return shown.map(view).collect();
    }
    let mut actions = state
        .selected
        .map_or_else(Vec::new, |p| state.options_of(p));
    actions.extend(state.extras());
    if state.may_wait() {
        actions.push(Action::Roll);
    }
    if state.can_continue() {
        actions.push(Action::Continue);
    }
    let view = |action| ActionView {
        id: action_id(action),
        label: label_of(state, action),
    };
    actions.into_iter().map(view).collect()
}

fn label_of(state: &Match, action: Action) -> String {
    let name = |pawn| state.number(state.turn, pawn);
    let value = match state.stage {
        Stage::Spend { value, .. } => value,
        _ => 0,
    };
    // What it is worth: a 6 can be a 7.
    let worth = match state.stage {
        Stage::Spend { bonus: false, .. } => state.roll_worth(state.turn, value),
        _ => value,
    };
    match action {
        Action::Move(_) => format!("Move {worth}"),
        Action::Bank(pawn) => {
            let who = (state.turn, pawn);
            let points = state.team()[pawn].points.saturating_add(worth);
            let cost = state.key_cost(who);
            if points >= cost && state.waits_for_lap(who) {
                format!(
                    "Bank {worth} ({}/{cost}: the key needs a full lap)",
                    cost - 1
                )
            } else if points >= cost {
                format!("Bank {worth}: build the key")
            } else {
                format!("Bank {worth} ({points}/{cost})")
            }
        }
        Action::Pass(to) => {
            let duels = match state.pass_duels(to, value).map_or(0, |foes| foes.len()) {
                0 => "no duels".into(),
                1 => "1 duel".into(),
                n => format!("{n} duels"),
            };
            format!("Pass the key to {} ({duels})", name(to))
        }
        Action::Give { from, to } if state.team()[from].has_key => {
            format!("Give the key: {} → {}", name(from), name(to))
        }
        Action::Give { from, to } => {
            let points = state.team()[from].points;
            format!("Give {points} points: {} → {}", name(from), name(to))
        }
        Action::Roll => "Roll".into(),
        Action::Step { pawn, ability, to } => {
            let name = catalog::get(ability).name;
            let from = state.team()[pawn].progress.unwrap_or(0);
            let steps = to.abs_diff(from);
            let way = if to < from { "back " } else { "" };
            if steps < 2 * CELL_SIZE {
                format!("{name}: move {way}{steps}")
            } else {
                format!("{name}: move")
            }
        }
        Action::Use { pawn, ability: 0 } => format!("Bring out {}", name(pawn)),
        Action::Use { pawn, ability } => {
            let ability_name = catalog::get(ability).name;
            match state.cost_to_use(ability) {
                0 => format!("{ability_name} ({})", name(pawn)),
                n => format!("{ability_name} ({}, {n} points)", name(pawn)),
            }
        }
        Action::Continue if state.stage == Stage::End => "End turn".into(),
        Action::Continue => "Go on".into(),
    }
}
