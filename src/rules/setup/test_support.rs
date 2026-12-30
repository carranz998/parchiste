//! What the tests change in the draft.

use super::{AbilityRef, Draft};

impl Draft {
    /// Nobody can pick this ability any more.
    pub(in crate::rules) fn forbid(&mut self, ability: AbilityRef) {
        self.taken.insert(ability);
    }
}
