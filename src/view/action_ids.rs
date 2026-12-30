//! The numbers the apps know the actions and the answers by.

use crate::config::MAX_PAWN_COUNT;
use crate::rules::Action;

/// Ids from here on answer a question, by the place of the choice.
pub const FIRST_ANSWER: u32 = 4_000_000_000;

/// Ids of [`Action::Use`] start here, and those of [`Action::Step`] after the
/// plain actions.
const FIRST_USE: u32 = 3_900_000_000;

const FIRST_STEP: u32 = 1000;

/// More than the abilities there are.
const ABILITIES: u32 = 1024;

/// The number the apps know an action by. It says what the action is, so one
/// from an old view never does something else.
pub fn action_id(action: Action) -> u32 {
    let pawns = MAX_PAWN_COUNT as u32;
    let (kind, a, b) = match action {
        Action::Move(pawn) => (0, pawn, 0),
        Action::Bank(pawn) => (1, pawn, 0),
        Action::Pass(to) => (2, to, 0),
        Action::Give { from, to } => (3, from, to),
        Action::Continue => (4, 0, 0),
        Action::Roll => (5, 0, 0),
        // The largest board has 150 000 squares, so this fits.
        Action::Step { pawn, ability, to } => {
            let step = (to as u32 * ABILITIES + u32::from(ability)) * pawns + pawn as u32;
            return FIRST_STEP + step;
        }
        Action::Use { pawn, ability } => {
            return FIRST_USE + u32::from(ability) * pawns + pawn as u32;
        }
    };
    ((kind * MAX_PAWN_COUNT + a) * MAX_PAWN_COUNT + b) as u32
}

/// The action with an [`action_id`], possible or not.
pub fn action_of(id: u32) -> Option<Action> {
    let pawns = MAX_PAWN_COUNT as u32;
    if let Some(id) = id.checked_sub(FIRST_USE) {
        return Some(Action::Use {
            pawn: (id % pawns) as usize,
            ability: u16::try_from(id / pawns).ok()?,
        });
    }
    if let Some(id) = id.checked_sub(FIRST_STEP) {
        let step = id / pawns;
        return Some(Action::Step {
            pawn: (id % pawns) as usize,
            ability: (step % ABILITIES) as u16,
            to: (step / ABILITIES) as usize,
        });
    }
    let id = id as usize;
    let (from, to) = (id / MAX_PAWN_COUNT % MAX_PAWN_COUNT, id % MAX_PAWN_COUNT);
    match id / (MAX_PAWN_COUNT * MAX_PAWN_COUNT) {
        0 => Some(Action::Move(from)),
        1 => Some(Action::Bank(from)),
        2 => Some(Action::Pass(from)),
        3 => Some(Action::Give { from, to }),
        4 => Some(Action::Continue),
        5 => Some(Action::Roll),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{catalog, PAWN_COUNT};

    #[test]
    fn actions_of_the_last_pawn_keep_their_id() {
        let pawn = MAX_PAWN_COUNT - 1;
        let ability = catalog::COUNT as u16;
        // The end of the longest trip on the largest board.
        let to = 170_000;
        for action in [
            Action::Move(pawn),
            Action::Bank(pawn),
            Action::Pass(pawn),
            Action::Give { from: pawn, to: 0 },
            Action::Give { from: 0, to: pawn },
            Action::Continue,
            Action::Roll,
            Action::Step { pawn, ability, to },
            Action::Use { pawn, ability },
        ] {
            assert_eq!(action_of(action_id(action)), Some(action));
        }
        let last = action_id(Action::Use { pawn, ability });
        assert!(last < FIRST_ANSWER);
        assert!(action_id(Action::Step { pawn, ability, to }) < FIRST_USE);
    }

    #[test]
    fn every_action_has_its_own_id() {
        for id in 0..100 {
            if let Some(action) = action_of(id) {
                assert_eq!(action_of(action_id(action)), Some(action));
            }
        }
        let give = Action::Give { from: 2, to: 1 };
        assert_eq!(action_of(action_id(give)), Some(give));
        assert_eq!(
            action_of(action_id(Action::Continue)),
            Some(Action::Continue)
        );
    }

    #[test]
    fn abilities_have_action_ids_of_their_own() {
        let mut ids = std::collections::HashSet::new();
        let mut check = |action: Action| {
            let id = action_id(action);
            assert_eq!(action_of(id), Some(action));
            assert!(id < FIRST_ANSWER && ids.insert(id), "{action:?}");
        };
        check(Action::Continue);
        check(Action::Roll);
        for pawn in 0..PAWN_COUNT {
            check(Action::Move(pawn));
            check(Action::Bank(pawn));
            for ability in [1, 40, catalog::COUNT as u16] {
                check(Action::Use { pawn, ability });
                for to in [0, 7, 150_000] {
                    check(Action::Step { pawn, ability, to });
                }
            }
        }
    }
}
