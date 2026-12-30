//! What the tests change in the state of the abilities.

use super::AbilityState;

impl AbilityState {
    /// Everybody can use every ability again.
    pub(in crate::rules) fn renew_all(&mut self) {
        self.spent.clear();
    }
}
