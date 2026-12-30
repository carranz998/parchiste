//! The rules of the Parchís key variant: whose turn it is, where the pawns are,
//! what a roll can be spent on and what comes of it.
//!
//! A pawn enters its hallway only while it carries its team's key, and each key
//! opens it once. A team builds a key by banking [`Match::key_points`] points of dice
//! on a pawn that has done a full lap. So a roll buys one action: a move, a bank
//! or a pass of the key.
//!
//! Every pawn can also have an ability, drafted before the first turn. Each
//! changes some rules, as said in [`changes`]. The code of a rule is in one place
//! and asks who changes it, never for one ability: [`moves`] for the
//! movement, [`landing`] for where it ends, [`capture`], [`points`] for banking and the key, [`pass`],
//! [`turn`] for the rolls and the ends of a turn, [`uses`] for the ones the
//! player starts, and [`setup`] for the draft. Every ability is written in [`abilities`], and known by its name: see
//! [`catalog`]. When an ability has a choice, the match stops with a
//! question, for any player: see [`ask`].
//!
//! What they all talk about is in [`model`], and what a [`Match`] is made of in
//! [`effects`], [`turn_state`], [`ability_state`], [`points`] and [`ask`].
//!
//! This module draws nothing and rolls nothing: [`crate::api`] hands it the
//! dice and [`crate::view`] shows the result. The teams that nobody plays by hand are
//! in [`crate::auto`], which judges a match by its [`outlook`].

mod abilities;
mod ability_state;
mod ask;
mod capture;
pub mod catalog;
mod changes;
mod effects;
mod landing;
mod model;
mod moves;
mod outlook;
mod pass;
mod points;
mod prices;
mod query;
mod save;
mod setup;
pub mod tags;
mod turn;
mod turn_state;
mod uses;

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::board::Board;

use ability_state::AbilityState;
use ask::{Replay, Res, Todo};
use changes::{Cost, Rule};
use effects::Effect;
use model::{AGAIN_LIMIT, AGAIN_ROLL};
use moves::Plan;
use points::KeyCosts;
use turn_state::{Bind, Only, TurnState};

pub use ask::Choice;
pub use catalog::AbilityRef;
pub use effects::Token;
#[cfg(test)]
pub use model::PAWN_COUNT;
pub use model::{Action, Die, Pawn, Pawns, Stage, Walk, Who, SPAWN_ROLL};
pub use outlook::{Outlook, PawnOutlook, Place};
pub use prices::LEAST_KEY;
pub use setup::Draft;

/// A game in progress.
///
/// What belongs together is in a struct of its own. They are saved as if all their
/// fields were here, so the matches saved before there were any can be read.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Match {
    /// Not saved: see [`Match::placed_on`].
    #[serde(skip)]
    pub board: Arc<Board>,
    pub pawns: Pawns,
    /// The player whose turn it is, or the winner once the game is over.
    pub turn: usize,
    /// Turns each player has started.
    turns: Vec<u32>,
    /// The last roll, whoever rolled it.
    pub roll: Option<u32>,
    /// Who rolled it.
    #[serde(default)]
    roller: Option<usize>,
    pub stage: Stage,
    /// The pawn clicked last, of the player whose turn it is.
    pub selected: Option<usize>,
    /// true once the selected pawn has been clicked with a roll to spend, so
    /// the next click on it moves it.
    pub confirming: bool,
    /// true if there was a duel since the last roll or action.
    pub dueled: bool,
    pub draft: Draft,
    /// The players that play by themselves.
    pub automatic: BTreeSet<usize>,
    /// The markers on the board.
    pub tokens: Vec<Token>,
    effects: Vec<Effect>,
    /// The turn in progress.
    #[serde(flatten)]
    now: TurnState,
    #[serde(flatten)]
    abilities: AbilityState,
    #[serde(flatten)]
    costs: KeyCosts,
    #[serde(flatten)]
    replay: Replay,
    /// Moves inside moves, to stop two markers from bouncing a pawn for ever.
    depth: u32,
    /// Every ability that did something, for the tests.
    #[cfg(test)]
    #[serde(skip)]
    pub fired: BTreeSet<AbilityRef>,
}

impl Match {
    /// A game without abilities.
    pub fn new(board: Board) -> Self {
        let (players, pawns) = (board.player_count(), board.pawn_count());
        let mut turns = vec![0; players];
        turns[0] = 1;
        Self {
            pawns: vec![vec![Pawn::default(); pawns]; players],
            board: Arc::new(board),
            turn: 0,
            turns,
            roll: None,
            roller: None,
            stage: Stage::Roll,
            selected: None,
            confirming: false,
            dueled: false,
            draft: Draft::default(),
            automatic: BTreeSet::new(),
            tokens: Vec::new(),
            effects: Vec::new(),
            now: TurnState::first(pawns),
            abilities: AbilityState::new(players, pawns),
            costs: KeyCosts::new(players),
            replay: Replay::default(),
            depth: 0,
            #[cfg(test)]
            fired: BTreeSet::new(),
        }
    }

    // What the player does.

    /// Applies a roll. Does nothing unless one is due.
    pub fn roll(&mut self, value: u32, die: Die) {
        if self.stage == Stage::Roll && self.asking().is_none() {
            self.go(Todo::Roll(value), die);
        }
    }

    /// Does an action. Does nothing if it is not one of the possible ones.
    pub fn act(&mut self, action: Action, die: Die) {
        let possible = self.asking().is_none()
            && match action {
                Action::Continue => self.can_continue(),
                Action::Roll => self.stage == Stage::Roll,
                _ => self.options().contains(&action) || self.extras().contains(&action),
            };
        if possible {
            self.now.memory.acted = true;
            self.go(Todo::Act(action), die);
        }
    }

    /// Selects a pawn, or moves it if it was the last one clicked since there
    /// is a roll to spend.
    pub fn click(&mut self, pawn: usize, die: Die) {
        if self.asking().is_some() {
            return;
        }
        let again = self.confirming && self.selected == Some(pawn);
        if again && self.destination(pawn).is_some() {
            self.act(Action::Move(pawn), die);
        } else if self.is_selectable(pawn) {
            self.selected = Some(pawn);
            self.confirming = matches!(self.stage, Stage::Spend { .. });
        }
    }

    // What the player can do.

    /// The actions the pending roll or bonus can be spent on.
    pub fn options(&self) -> Vec<Action> {
        let Stage::Spend { value, bonus } = self.stage else {
            return Vec::new();
        };
        let mut options = Vec::new();
        for pawn in 0..self.pawn_count() {
            let who = (self.turn, pawn);
            for plan in self.plans(who, value, bonus) {
                let action = match plan.by {
                    None => Action::Move(pawn),
                    Some(ability) => Action::Step {
                        pawn,
                        ability,
                        to: plan.to,
                    },
                };
                if !options.contains(&action) {
                    options.push(action);
                }
            }
            if !bonus && self.can_bank(who) {
                options.push(Action::Bank(pawn));
            }
            if !bonus && self.throw_to(who, value).is_some() {
                options.push(Action::Pass(pawn));
            }
            options.extend(self.uses_of(who, false));
        }
        // A 6 has to break a barrier, if one of its pawns can move.
        if value == AGAIN_ROLL && !bonus {
            let breaks = |p: usize| self.in_block((self.turn, p));
            if options
                .iter()
                .any(|o| matches!(*o, Action::Move(p) if breaks(p)))
            {
                options.retain(
                    |o| matches!(*o, Action::Move(p) | Action::Step { pawn: p, .. } if breaks(p)),
                );
            }
        }
        options
    }

    /// The options that use a pawn. A pass uses the pawn it starts from.
    pub fn options_of(&self, pawn: usize) -> Vec<Action> {
        let mut options = self.options();
        options.retain(|option| match *option {
            Action::Move(p) | Action::Bank(p) | Action::ComeOut(p) => p == pawn,
            Action::Step { pawn: p, .. } | Action::Use { pawn: p, .. } => p == pawn,
            _ => self.pawns[self.turn][pawn].has_key,
        });
        options
    }

    /// Everything that can be done now for free, in any order.
    pub fn extras(&self) -> Vec<Action> {
        let mut extras = self.gifts();
        if !matches!(self.stage, Stage::Over | Stage::Draft) {
            for pawn in 0..self.pawn_count() {
                extras.extend(self.uses_of((self.turn, pawn), true));
            }
        }
        extras
    }

    /// true while the game only waits in case the player does something free.
    pub fn can_continue(&self) -> bool {
        match self.stage {
            Stage::End => true,
            // What an ability adds can always be left.
            Stage::Spend { .. } => self.options().iter().all(|o| !o.is_plain()),
            Stage::Roll | Stage::Over | Stage::Draft => false,
        }
    }

    /// true if the player can use an ability before rolling, so the dice waits
    /// for them.
    pub fn may_wait(&self) -> bool {
        self.stage == Stage::Roll
            && self.extras().iter().any(|a| match a {
                Action::Use { ability, .. } => {
                    ability.power().is_some_and(|p| p.cost == Cost::BeforeRoll)
                }
                _ => false,
            })
    }

    /// Where the pending roll or bonus takes a pawn, or `None` if it cannot
    /// move.
    pub fn destination(&self, pawn: usize) -> Option<usize> {
        let Stage::Spend { value, bonus } = self.stage else {
            return None;
        };
        let plans = self.plans((self.turn, pawn), value, bonus);
        plans.first().filter(|p| p.by.is_none()).map(|p| p.to)
    }

    /// true if a click on a pawn does something: with a roll to spend, for the
    /// pawns it can be spent on; before the roll, for the pawns on their way.
    pub fn is_selectable(&self, pawn: usize) -> bool {
        match self.stage {
            Stage::Spend { .. } => !self.options_of(pawn).is_empty(),
            Stage::Roll => self.team()[pawn]
                .progress
                .is_some_and(|p| p < self.board.trip_length()),
            Stage::End | Stage::Over | Stage::Draft => false,
        }
    }

    // What comes of it.

    fn perform(&mut self, todo: Todo) -> Res {
        self.depth = 0;
        match todo {
            Todo::Start => {
                self.dueled = false;
                self.set_up()?;
                self.begin(false)?;
            }
            Todo::Roll(value) => {
                self.dueled = false;
                self.rolled(value)?;
            }
            Todo::Act(action) => {
                self.dueled = false;
                match action {
                    Action::Give { from, to } => {
                        self.give((self.turn, from), (self.turn, to))?;
                        // What the selected pawn can do may have changed.
                        self.reselect();
                    }
                    Action::Continue if self.stage == Stage::End => self.next_player()?,
                    Action::Continue => self.after_action()?,
                    Action::Roll => {
                        let value = self.die()?;
                        self.rolled(value)?;
                    }
                    Action::Use { pawn, ability } if self.is_free(ability) => {
                        self.do_use((self.turn, pawn), ability)?;
                        self.reselect();
                    }
                    _ => self.spend(action)?,
                }
            }
        }
        self.run()
    }

    fn reselect(&mut self) {
        self.confirming = false;
        self.selected = self.selected.filter(|&pawn| self.is_selectable(pawn));
    }

    fn wait_to_spend(&mut self, value: u32, bonus: bool) {
        self.stage = Stage::Spend { value, bonus };
        // A pawn selected before the roll stays so, if it can use it.
        self.reselect();
    }

    /// Goes on until the player has something to choose.
    fn run(&mut self) -> Res {
        loop {
            // A free action could have brought the last pawn to the goal.
            if self.has_won() {
                self.win();
                return Ok(());
            }
            let idle = self.extras().is_empty();
            match (self.stage, &self.options()[..]) {
                // The pending roll or bonus is lost.
                (Stage::Spend { .. }, []) if idle => self.after_action()?,
                // Nothing to choose: it is done without asking.
                (Stage::Spend { .. }, &[only]) if idle && only.is_plain() => self.spend(only)?,
                (Stage::End, _) if idle => self.next_player()?,
                _ => return Ok(()),
            }
        }
    }

    /// Spends the pending roll or bonus on one of the [`Match::options`].
    fn spend(&mut self, action: Action) -> Res {
        let Stage::Spend { value, bonus } = self.stage else {
            return Ok(());
        };
        self.selected = None;
        let done = match action {
            Action::Move(pawn) => self.move_by((self.turn, pawn), None, None, value, bonus)?,
            Action::Step { pawn, ability, to } => {
                self.move_by((self.turn, pawn), Some(ability), Some(to), value, bonus)?
            }
            Action::Bank(pawn) => {
                self.now.last_used = Some(pawn);
                self.now.memory.used.insert(pawn);
                self.bank((self.turn, pawn), value)?;
                true
            }
            Action::Pass(to) => {
                if let Some(throw) = self.throw_to((self.turn, to), value) {
                    self.throw_key(throw)?;
                }
                true
            }
            Action::ComeOut(pawn) => {
                self.now.memory.used.insert(pawn);
                self.come_out((self.turn, pawn))?;
                true
            }
            Action::Use { pawn, ability } => {
                self.now.memory.used.insert(pawn);
                self.do_use((self.turn, pawn), ability)?
            }
            _ => false,
        };
        if done {
            // The same roll again, for another kind of action.
            for (w, ability) in self.armed(Rule::UseRollTwice).iter().map(|s| s.by()) {
                if w.0 == self.turn && !bonus {
                    self.set(w, ability, 0);
                    let what = match action {
                        Action::Bank(_) => Only::NoBank,
                        Action::Pass(_) => Only::NoPass,
                        _ => Only::NoMove,
                    };
                    self.now
                        .rests
                        .push((value, Some(Bind { pawn: None, what })));
                }
            }
            self.after_action()
        } else {
            // A foe stopped it, or only changed the roll: it is still there.
            self.reselect();
            Ok(())
        }
    }

    /// Moves a pawn with the pending roll or bonus. false if a foe stopped it,
    /// so the roll is still there.
    fn move_by(
        &mut self,
        who: Who,
        ability: Option<AbilityRef>,
        to: Option<usize>,
        value: u32,
        bonus: bool,
    ) -> Res<bool> {
        let mut plans = self.plans(who, value, bonus).into_iter();
        let same = |p: &Plan| p.by == ability && to.is_none_or(|to| p.to == to);
        let Some(plan) = plans.find(same) else {
            return Ok(true);
        };
        let from = plan.from;
        let to = plan.to;
        self.now.last_used = Some(who.1);
        self.now.memory.used.insert(who.1);
        if self.travel(plan)? {
            return Ok(true);
        }
        self.now.barred.push((who.1, to));
        debug_assert!(self.pawns[who.0][who.1].progress.is_some() || from == 0);
        Ok(false)
    }

    /// Changes a pawn's place and records it. Going home, it loses all it has.
    fn put(&mut self, who: Who, to: Option<usize>, path: &[usize]) {
        let before = self.pawns.clone();
        let (lapped, behind) = self.laps_after(who, to, path);
        let moved = &mut self.pawns[who.0][who.1];
        match to {
            Some(_) => {
                moved.progress = to;
                moved.lapped = lapped;
                moved.behind = behind;
            }
            None => *moved = Pawn::default(),
        }
        if before[who.0][who.1].progress == to {
            return;
        }
        self.replay.note(Walk {
            player: who.0,
            pawn: who.1,
            path: path.to_vec(),
            before,
            after: self.pawns.clone(),
        });
    }

    /// What comes after an action: the win, a bonus, another roll or the end of
    /// the turn.
    fn after_action(&mut self) -> Res {
        self.now.bind = None;
        self.now.bonus = None;
        self.now.barred.clear();
        self.confirming = false;
        if self.has_won() {
            self.win();
            return Ok(());
        }
        if let Some(bonus) = self.now.bonuses.pop() {
            return self.start_bonus(bonus);
        }
        if let Some((value, bind)) = self.now.rests.pop() {
            self.now.bind = bind;
            self.wait_to_spend(value, false);
            return Ok(());
        }
        if self.next_roll() {
            return Ok(());
        }
        if self.now.sixes == AGAIN_LIMIT && self.roll == Some(AGAIN_ROLL) && !self.now.quiet {
            // Once, even if the turn goes on.
            self.now.sixes += 1;
            self.punish()?;
        }
        if !self.now.memory.ended {
            self.now.memory.ended = true;
            self.finish_turn()?;
        }
        // Either could give more to do.
        if let Some(bonus) = self.now.bonuses.pop() {
            return self.start_bonus(bonus);
        }
        if !self.next_roll() {
            self.stage = Stage::End;
            self.selected = None;
        }
        Ok(())
    }

    /// Waits for the next roll of this turn, if there is one.
    fn next_roll(&mut self) -> bool {
        if std::mem::take(&mut self.now.encore) {
            self.now.quiet = false;
        } else if let Some(quiet) = self.now.extra.pop() {
            self.now.quiet = quiet;
        } else {
            return false;
        }
        self.stage = Stage::Roll;
        true
    }

    fn has_won(&self) -> bool {
        self.stage != Stage::Draft && self.homes(self.turn) == self.pawn_count()
    }

    fn win(&mut self) {
        self.stage = Stage::Over;
        self.selected = None;
        self.confirming = false;
    }

    // What to tell the players.

    /// The player and the roll to show while the pawns of the last action move:
    /// who did it, with their roll if they have made one. A turn that has just
    /// started does not show yet.
    pub fn shown_moving(&self) -> (usize, Option<u32>) {
        if self.stage != Stage::Roll || self.roller == Some(self.turn) {
            return (self.turn, self.roll);
        }
        match self.roller {
            Some(roller) if !self.now.memory.acted => (roller, self.roll),
            _ => (self.turn, None),
        }
    }

    /// The player and the roll to show after that. Both change at once: with
    /// `rolls_next`, when the dice is about to roll by itself, the last roll
    /// stays with who made it until then. Otherwise somebody has to do something
    /// first, so it is that player, with no roll if it is not theirs.
    pub fn shown_resting(&self, rolls_next: bool) -> (usize, Option<u32>) {
        if rolls_next {
            return self.shown_moving();
        }
        let to_act = self.to_act();
        let old = self.stage == Stage::Roll && self.roller != Some(to_act);
        (to_act, self.roll.filter(|_| !old))
    }

    /// What the player has to do, as short as possible, or who won. Empty when
    /// there is nothing to do or an automatic player does it.
    pub fn message(&self) -> String {
        if self.stage == Stage::Over {
            return format!("Player {} wins!", self.turn + 1);
        }
        if self.is_automatic(self.to_act()) {
            return String::new();
        }
        if let Some(ask) = self.asking() {
            return ask.text.clone();
        }
        match self.stage {
            Stage::Draft => "Pick an ability".into(),
            Stage::Roll if !self.may_wait() => String::new(),
            Stage::Spend { value, bonus } if !self.can_continue() => {
                match self.selected {
                    // The dice does not show a bonus.
                    None if bonus => format!("Pick a pawn: +{value}"),
                    None => "Pick a pawn".into(),
                    Some(_) => "Pick an action".into(),
                }
            }
            _ => "Pick an action".into(),
        }
    }
}

#[cfg(test)]
mod ability_tests;
#[cfg(test)]
pub mod test_support;
#[cfg(test)]
mod tests;
