//! The abilities of the pawns: who has each, and which cannot be used now.
//!
//! Nothing else changes these fields, so what is worked out from `kits` is always
//! up to date.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::catalog::{AbilityRef, Limit};
use super::changes::Rule;
use super::model::Who;

/// Each pawn's abilities, by player.
pub(super) type Kits = Vec<Vec<Vec<AbilityRef>>>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct AbilityState {
    kits: Kits,
    /// The rules they change, one bit each, to rule the others out fast. Not
    /// saved: `kits` says it.
    #[serde(skip)]
    changed: [u64; Rule::WORDS],
    /// Abilities that cannot be used again yet.
    #[serde(with = "super::save::pairs")]
    spent: BTreeMap<(Who, AbilityRef), Limit>,
    /// What an ability remembers of its pawn.
    #[serde(with = "super::save::pairs")]
    vars: BTreeMap<(Who, AbilityRef), i64>,
    /// Abilities pawns only have until the end of the turn.
    loans: Vec<(Who, AbilityRef)>,
}

impl AbilityState {
    /// Without any ability.
    pub(super) fn new(players: usize, pawns: usize) -> Self {
        Self {
            kits: vec![vec![Vec::new(); pawns]; players],
            changed: [0; Rule::WORDS],
            spent: BTreeMap::new(),
            vars: BTreeMap::new(),
            loans: Vec::new(),
        }
    }

    // Who has them.

    /// true if no pawn has any.
    pub(super) fn is_empty(&self) -> bool {
        self.kits.iter().flatten().all(Vec::is_empty)
    }

    pub(super) fn kits(&self) -> &Kits {
        &self.kits
    }

    pub(super) fn kit(&self, who: Who) -> &[AbilityRef] {
        self.kits.get(who.0).map_or(&[], |team| &team[who.1])
    }

    /// true if every pawn of a player has one.
    pub(super) fn is_full(&self, player: usize) -> bool {
        self.kits[player].iter().all(|kit| !kit.is_empty())
    }

    pub(super) fn set_kit(&mut self, who: Who, kit: Vec<AbilityRef>) {
        self.kits[who.0][who.1] = kit;
        self.learn();
    }

    pub(super) fn set_kits(&mut self, kits: Kits) {
        self.kits = kits;
        self.learn();
    }

    /// Notes what the abilities there are change.
    pub(super) fn learn(&mut self) {
        self.changed = [0; Rule::WORDS];
        for &ability in self.kits.iter().flatten().flatten() {
            for change in ability.parts.changes {
                let bit = change.rule as usize;
                self.changed[bit / 64] |= 1 << (bit % 64);
            }
        }
    }

    /// true if the ability of some pawn changes a rule.
    pub(super) fn change(&self, rule: Rule) -> bool {
        let bit = rule as usize;
        self.changed[bit / 64] >> (bit % 64) & 1 == 1
    }

    /// A pawn has another ability until the end of the turn.
    pub(super) fn lend(&mut self, who: Who, ability: AbilityRef) {
        let mut kit = self.kit(who).to_vec();
        if !kit.contains(&ability) {
            kit.push(ability);
            self.set_kit(who, kit);
            self.refresh(who, ability);
            self.loans.push((who, ability));
        }
    }

    pub(super) fn is_lent(&self, who: Who, ability: AbilityRef) -> bool {
        self.loans.contains(&(who, ability))
    }

    /// What was borrowed goes back.
    pub(super) fn return_loans(&mut self) {
        for (who, ability) in std::mem::take(&mut self.loans) {
            let mut kit = self.kit(who).to_vec();
            kit.retain(|&other| other != ability);
            self.set_kit(who, kit);
        }
    }

    // Their limits.

    /// true if a pawn cannot use an ability again yet.
    pub(super) fn is_spent(&self, who: Who, ability: AbilityRef) -> bool {
        self.spent.contains_key(&(who, ability))
    }

    /// Notes that a pawn used an ability, if there is a limit to it.
    pub(super) fn spend(&mut self, who: Who, ability: AbilityRef) {
        if let Some(limit) = ability.limit() {
            self.spent.insert((who, ability), limit);
        }
    }

    /// A pawn can use an ability again.
    pub(super) fn refresh(&mut self, who: Who, ability: AbilityRef) {
        self.spent.remove(&(who, ability));
    }

    /// A team can use again its abilities with some limit.
    pub(super) fn renew(&mut self, team: usize, limit: Limit) {
        self.spent.retain(|&(w, _), l| w.0 != team || *l != limit);
    }

    /// Everybody can use every ability again.
    #[cfg(test)]
    pub(super) fn renew_all(&mut self) {
        self.spent.clear();
    }

    // What they remember.

    /// What an ability remembers of its pawn, or 0.
    pub(super) fn var(&self, who: Who, ability: AbilityRef) -> i64 {
        self.vars.get(&(who, ability)).copied().unwrap_or(0)
    }

    pub(super) fn set_var(&mut self, who: Who, ability: AbilityRef, n: i64) {
        if n == 0 {
            self.vars.remove(&(who, ability));
        } else {
            self.vars.insert((who, ability), n);
        }
    }

    /// The abilities that change a rule forget `n`.
    pub(super) fn forget(&mut self, rule: Rule, n: i64) {
        self.vars
            .retain(|&(_, ability), var| ability.change(rule).is_none() || *var != n);
    }
}
