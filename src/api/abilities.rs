//! The tags of the abilities, and the search among them.

use crate::rules::tags::{self, TagFilter};
#[cfg(doc)]
use crate::view::AbilityInfo;
use crate::view::{tag_groups, TagGroup};

/// Every tag an ability can have, by what it is about.
#[uniffi::export]
pub fn all_tags() -> Vec<TagGroup> {
    tag_groups()
}

/// The abilities, by [`AbilityInfo::name`], with every word of `text` in
/// their texts or tags, that every one of the `filters` accepts. The apps make
/// one filter for each group of [`all_tags`] with any tag chosen.
#[uniffi::export]
pub fn search_abilities(text: String, filters: Vec<TagFilter>) -> Vec<String> {
    let found = tags::search(&text, &filters);
    found
        .into_iter()
        .map(|ability| ability.name.to_string())
        .collect()
}
