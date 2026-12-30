use std::collections::HashSet;

use super::*;

#[test]
fn no_two_abilities_or_groups_share_a_name() {
    let mut names = HashSet::new();
    assert!(
        all().all(|ability| names.insert(ability.name())),
        "{names:?}"
    );
    let mut groups = HashSet::new();
    assert!(GROUPS.iter().all(|g| groups.insert(g.name)), "{groups:?}");
}

#[test]
fn every_ability_can_be_read_and_does_something() {
    for ability in all() {
        let texts = [ability.name, ability.effect, ability.group()];
        assert!(texts.iter().all(|t| !t.trim().is_empty()), "{ability:?}");
        let does = !ability.parts.changes.is_empty() || ability.parts.power.is_some();
        assert!(does, "{ability:?} does nothing");
    }
}
