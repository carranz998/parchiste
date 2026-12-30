//! The abilities and their tags, as the players read them.

use crate::rules::{catalog, tags, Match};

use super::records::{AbilityInfo, TagGroup};

/// Every ability there is, in order, with what it costs on the board of a match.
pub fn abilities_of(state: &Match) -> Vec<AbilityInfo> {
    let info = |number: u16| {
        let ability = catalog::get(number);
        AbilityInfo {
            number: number.into(),
            name: ability.name.into(),
            group: catalog::GROUPS[ability.group - 1].into(),
            effect: state.effect_text(number),
            nerf: state.nerf_text(number),
            tags: ability.tags.iter().map(|&t| t.into()).collect(),
        }
    };
    catalog::numbers().map(info).collect()
}

/// Every tag an ability can have, by what it is about.
pub fn tag_groups() -> Vec<TagGroup> {
    let group = |&(name, tags): &(&str, &[&str])| TagGroup {
        name: name.into(),
        tags: tags.iter().map(|&t| t.into()).collect(),
    };
    tags::DIMENSIONS.iter().map(group).collect()
}
