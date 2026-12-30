//! Before the first turn: the draft of the abilities, and what some of them do
//! then.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::board::Board;

use super::ability_state::Kits;
use super::ask::{Res, Todo};
use super::catalog::{self, AbilityRef};
use super::changes::Rule;
use super::model::{Die, Stage, Who, SQUARE_CAPACITY};
use super::Match;

/// The draft: the teams pick in turn, one ability at a time, until each pawn
/// has one. An ability that was picked cannot be picked again.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Draft {
    /// Who picks next, and after them.
    queue: Vec<usize>,
    /// Abilities nobody can pick any more.
    taken: BTreeSet<AbilityRef>,
    /// The next one is not picked, but banned.
    banning: bool,
    /// Players who picked an extra one, to keep the best four.
    spare: Vec<usize>,
    /// The draft and the abilities of every pawn before each pick that a person
    /// made, to go back to.
    history: Vec<(Draft, Kits)>,
}

impl Draft {
    pub fn player(&self) -> usize {
        self.queue.first().copied().unwrap_or(0)
    }

    pub fn is_taken(&self, ability: AbilityRef) -> bool {
        self.taken.contains(&ability)
    }

    pub fn taken(&self) -> impl Iterator<Item = AbilityRef> + '_ {
        self.taken.iter().copied()
    }

    #[cfg(test)]
    pub(super) fn forbid(&mut self, ability: AbilityRef) {
        self.taken.insert(ability);
    }

    /// true if the next ability is taken out of the game instead of picked.
    pub fn is_banning(&self) -> bool {
        self.banning
    }
}

impl Match {
    /// A game that starts with the draft.
    pub fn with_draft(board: Board) -> Self {
        let mut game = Self::new(board);
        let players = game.pawns.len();
        game.stage = Stage::Draft;
        game.turns[0] = 0;
        game.draft.queue = (0..players * game.pawn_count())
            .map(|i| i % players)
            .collect();
        game
    }

    /// true if the player picking has an ability in every pawn: this one would
    /// replace another, and can be left.
    pub fn is_spare_pick(&self) -> bool {
        self.stage == Stage::Draft
            && !self.draft.banning
            && self.abilities.is_full(self.draft.player())
    }

    /// Picks an ability for a pawn of the player whose pick it is, or bans it.
    /// Does nothing if it is taken or the pawn already has one.
    pub fn pick_ability(&mut self, pawn: usize, ability: AbilityRef, die: Die) {
        let spare = self.is_spare_pick();
        if self.stage != Stage::Draft || self.draft.is_taken(ability) || pawn >= self.pawn_count() {
            return;
        }
        let player = self.draft.player();
        if self.draft.banning {
            self.keep_draft();
            self.draft.taken.insert(ability);
            self.draft.banning = false;
            return self.end_draft(die);
        }
        if !self.kit((player, pawn)).is_empty() && !spare {
            return;
        }
        self.keep_draft();
        self.draft.taken.insert(ability);
        self.abilities.set_kit((player, pawn), vec![ability]);
        self.draft.queue.remove(0);
        let queue = &mut self.draft.queue;
        let changes = |rule| ability.change(rule).is_some();
        if changes(Rule::PickAgain) {
            // Its next pick is now.
            if let Some(i) = queue.iter().position(|&p| p == player) {
                queue.remove(i);
                queue.insert(0, player);
            }
        }
        if changes(Rule::BanAbility) {
            queue.insert(0, player);
            self.draft.banning = true;
        }
        if changes(Rule::SparePick) && !self.draft.spare.contains(&player) {
            queue.push(player);
            self.draft.spare.push(player);
        }
        self.end_draft(die);
    }

    /// Leaves an extra pick.
    pub fn skip_pick(&mut self, die: Die) {
        if self.is_spare_pick() {
            self.keep_draft();
            self.draft.queue.remove(0);
            self.end_draft(die);
        }
    }

    /// Keeps the draft as it is, if a person is about to pick.
    fn keep_draft(&mut self) {
        if !self.is_automatic(self.draft.player()) {
            let history = std::mem::take(&mut self.draft.history);
            let before = (self.draft.clone(), self.abilities.kits().clone());
            self.draft.history = history;
            self.draft.history.push(before);
        }
    }

    /// true if there is a pick to take back. The one that ends the draft cannot
    /// be: the match has started.
    pub fn can_undo_pick(&self) -> bool {
        self.stage == Stage::Draft && !self.draft.history.is_empty()
    }

    /// Takes back the last pick, ban or skip that a person made, and what the
    /// automatic players picked after it. It is that person's pick again.
    pub fn undo_pick(&mut self) {
        if !self.can_undo_pick() {
            return;
        }
        let mut history = std::mem::take(&mut self.draft.history);
        if let Some((draft, kits)) = history.pop() {
            self.draft = Draft { history, ..draft };
            self.abilities.set_kits(kits);
        }
    }

    fn end_draft(&mut self, die: Die) {
        // The pick that a ban held back is over with it.
        if !self.draft.banning {
            while let Some(&next) = self.draft.queue.first() {
                let extra = self.draft.spare.contains(&next);
                if !self.abilities.is_full(next) || extra {
                    break;
                }
                self.draft.queue.remove(0);
            }
        }
        if self.draft.queue.is_empty() {
            self.draft.history.clear();
            self.stage = Stage::Roll;
            self.go(Todo::Start, die);
        }
    }

    /// Every ability nobody picked, banned or has.
    pub fn unpicked(&self) -> Vec<AbilityRef> {
        catalog::all()
            .filter(|ability| !self.draft.is_taken(*ability))
            .collect()
    }

    /// Asks for one of them, and takes it.
    pub(super) fn pick_unpicked(
        &mut self,
        who: Who,
        ability: AbilityRef,
    ) -> Res<Option<AbilityRef>> {
        let free = self.unpicked();
        let picked = self.pick_from(who, ability, "pick its new ability", &free)?;
        self.draft.taken.extend(picked);
        Ok(picked)
    }

    /// What some abilities do before the first turn.
    pub(super) fn set_up(&mut self) -> Res {
        for s in self.any(Rule::CopyAlly) {
            let w = s.who;
            let allies: Vec<Who> = self
                .of(w.0)
                .filter(|&p| p != w && self.own(p, Rule::CopyAlly).is_none())
                .collect();
            if let Some(a) = self.pick(w, s.ability, "copy whose ability?", &allies, false)? {
                self.fire(w, s.ability);
                let kit = self.kit(a).to_vec();
                self.abilities.set_kit(w, kit);
            }
        }
        for s in self.any(Rule::NemesisBonus) {
            let foes: Vec<Who> = self.all_pawns().filter(|p| p.0 != s.who.0).collect();
            if let Some(f) = self.pick(s.who, s.ability, "pick its nemesis", &foes, false)? {
                self.set(s.who, s.ability, self.code(f));
            }
        }
        for s in self.any(Rule::FirstKeyCost) {
            self.fire(s.who, s.ability);
            self.lower_cost(s.who.0, self.key_share(s.count()));
        }
        for s in self.any(Rule::StartOut) {
            let w = s.who;
            self.fire(w, s.ability);
            self.enter_at(w, 0);
            let mut others = self.homebodies(w.0);
            others.retain(|&p| p != w);
            if let Some(p) =
                self.pick(w, s.ability, "who starts on the board too?", &others, false)?
            {
                self.enter_at(p, 0);
            }
        }
        Ok(())
    }

    /// Puts a pawn on the board before the game, if there is room.
    fn enter_at(&mut self, who: Who, progress: usize) {
        if self.at_home(who) && self.pawns_at(who.0, progress, None).len() < SQUARE_CAPACITY {
            self.put(who, Some(progress), &[]);
        }
    }
}
