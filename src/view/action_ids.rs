//! What the apps know the actions and the answers by: a few words that say what
//! each one is, so an old one never does something else.

use crate::rules::{AbilityRef, Action};

/// The id of an action. The name of an ability goes last, as it can have spaces.
pub fn action_id(action: Action) -> String {
    match action {
        Action::Move(pawn) => format!("move {pawn}"),
        Action::Bank(pawn) => format!("bank {pawn}"),
        Action::Pass(to) => format!("pass {to}"),
        Action::Give { from, to } => format!("give {from} {to}"),
        Action::Continue => "continue".into(),
        Action::Roll => "roll".into(),
        Action::ComeOut(pawn) => format!("come-out {pawn}"),
        Action::Step { pawn, ability, to } => format!("step {pawn} {to} {}", ability.name()),
        Action::Use { pawn, ability } => format!("use {pawn} {}", ability.name()),
    }
}

/// The action with an [`action_id`], possible or not.
pub fn action_of(id: &str) -> Option<Action> {
    let (kind, rest) = id.split_once(' ').unwrap_or((id, ""));
    let pawn = || rest.parse().ok();
    Some(match kind {
        "move" => Action::Move(pawn()?),
        "bank" => Action::Bank(pawn()?),
        "pass" => Action::Pass(pawn()?),
        "come-out" => Action::ComeOut(pawn()?),
        "give" => {
            let (from, to) = rest.split_once(' ')?;
            Action::Give {
                from: from.parse().ok()?,
                to: to.parse().ok()?,
            }
        }
        "step" => {
            let (pawn, rest) = rest.split_once(' ')?;
            let (to, name) = rest.split_once(' ')?;
            Action::Step {
                pawn: pawn.parse().ok()?,
                ability: AbilityRef::find(name)?,
                to: to.parse().ok()?,
            }
        }
        "use" => {
            let (pawn, name) = rest.split_once(' ')?;
            Action::Use {
                pawn: pawn.parse().ok()?,
                ability: AbilityRef::find(name)?,
            }
        }
        "continue" if rest.is_empty() => Action::Continue,
        "roll" if rest.is_empty() => Action::Roll,
        _ => return None,
    })
}

/// The id of an answer to a question, by the place of the choice.
pub fn answer_id(choice: usize) -> String {
    format!("answer {choice}")
}

/// The place of the choice with an [`answer_id`].
pub fn answer_of(id: &str) -> Option<usize> {
    id.strip_prefix("answer ")?.parse().ok()
}

#[cfg(test)]
mod tests;
