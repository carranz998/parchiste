//! The abilities and their tags, as the players read them.

use crate::rules::{catalog, tags, AbilityRef, Match};

use super::records::{AbilityInfo, TagGroup};

/// Every ability there is, in order, with what it costs on the board of a match.
pub fn abilities_of(state: &Match) -> Vec<AbilityInfo> {
    let info = |ability: AbilityRef| AbilityInfo {
        name: ability.name.into(),
        group: ability.group().into(),
        effect: state.effect_text(ability),
        nerf: state.nerf_text(ability),
        tags: ability.tags.iter().map(|&t| t.into()).collect(),
    };
    catalog::all().map(info).collect()
}

/// Every tag an ability can have, by what it is about.
pub fn tag_groups() -> Vec<TagGroup> {
    let group = |&(name, tags): &(&str, &[&str])| TagGroup {
        name: name.into(),
        tags: tags.iter().map(|&t| t.into()).collect(),
    };
    tags::DIMENSIONS.iter().map(group).collect()
}
