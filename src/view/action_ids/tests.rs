use super::*;
use crate::rules::{catalog, test_support::PAWN_COUNT};

#[test]
fn every_action_has_an_id_of_its_own() {
    let mut ids = std::collections::HashSet::new();
    let mut check = |action: Action| {
        let id = action_id(action);
        assert_eq!(action_of(&id), Some(action));
        assert_eq!(answer_of(&id), None);
        assert!(ids.insert(id), "{action:?}");
    };
    check(Action::Continue);
    check(Action::Roll);
    for pawn in 0..PAWN_COUNT {
        check(Action::Move(pawn));
        check(Action::Bank(pawn));
        check(Action::Pass(pawn));
        check(Action::ComeOut(pawn));
        for to in 0..PAWN_COUNT {
            check(Action::Give { from: pawn, to });
        }
        for ability in catalog::all() {
            check(Action::Use { pawn, ability });
            for to in [0, 7, 150_000] {
                check(Action::Step { pawn, ability, to });
            }
        }
    }
}

#[test]
fn answers_are_not_actions() {
    assert_eq!(answer_of(&answer_id(12)), Some(12));
    assert_eq!(action_of(&answer_id(12)), None);
}

#[test]
fn what_is_not_an_id_is_no_action() {
    for id in [
        "",
        "move",
        "move x",
        "roll 1",
        "give 1",
        "step 1 2",
        "use 1 Nothing",
    ] {
        assert_eq!(action_of(id), None, "{id}");
    }
}
