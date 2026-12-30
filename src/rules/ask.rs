//! Stopping an action halfway to ask a player something or to roll a die.
//!
//! An action is plain code that calls [`Match::ask`] or [`Match::die`] wherever
//! it needs an answer. If there is none yet, it returns early with `?`, and
//! once there is one the action is done again from a copy of the match made
//! before it. The answers so far are kept in a log, so the second time it goes
//! through the same steps and gets one step further.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::board::Board;

use super::catalog::AbilityRef;
use super::model::{Action, Die, Walk, Who};
use super::Match;

/// One answer to a question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    /// The pawn it is about, which can be clicked instead.
    pub pawn: Option<Who>,
    /// The square of the track it is about, to click on it.
    pub cell: Option<usize>,
    /// The ability it is about.
    pub ability: Option<AbilityRef>,
}

/// A question for a player, not always the one whose turn it is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ask {
    pub player: usize,
    pub text: String,
    pub choices: Vec<Choice>,
}

/// Why an action stopped.
#[derive(Debug)]
pub(super) enum Halt {
    Die,
    Ask(Box<Ask>),
}

pub(super) type Res<T = ()> = Result<T, Halt>;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Paused {
    ask: Ask,
    saved: Match,
    todo: Todo,
    log: Vec<u32>,
}

/// A question, after the name of the ability that asks it, if one does.
fn heading(ability: Option<AbilityRef>, text: &str) -> String {
    match ability {
        None => text.into(),
        Some(ability) => format!("{}: {text}", ability.name()),
    }
}

/// What a player did, to do it again with more answers.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Todo {
    Start,
    Roll(u32),
    Act(Action),
}

/// The action in progress, to do it again from the start with more answers, and
/// what has moved. Only this module sees inside.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Replay {
    /// The question that stops the match.
    paused: Option<Box<Paused>>,
    /// The dice and answers of the action in progress, and how many it used.
    log: Vec<u32>,
    cursor: usize,
    /// Walks of the last action, and those of the ones before it.
    walks: Vec<Walk>,
    older: Vec<Walk>,
    /// Walks of the action in progress already shown.
    shown: usize,
}

impl Replay {
    /// Adds a walk to those of the action in progress.
    pub(super) fn note(&mut self, walk: Walk) {
        self.walks.push(walk);
    }

    /// Puts the copy of the match in a question, if there is one, on its board.
    pub(super) fn place_on(&mut self, board: &Arc<Board>) {
        if let Some(mut paused) = self.paused.take() {
            paused.saved = paused.saved.placed_on(Arc::clone(board));
            self.paused = Some(paused);
        }
    }
}

impl Match {
    /// The question to answer before anything else, if there is one.
    pub fn asking(&self) -> Option<&Ask> {
        self.replay.paused.as_ref().map(|p| &p.ask)
    }

    /// Answers it, by the place of a choice in its list.
    pub fn answer(&mut self, choice: usize, die: Die) {
        if self.asking().is_none_or(|ask| choice >= ask.choices.len()) {
            return;
        }
        if let Some(paused) = self.replay.paused.take() {
            let mut log = paused.log;
            log.push(choice as u32);
            let older = std::mem::take(&mut self.replay.older);
            self.redo(paused.saved, paused.todo, log, die);
            self.replay.older = older;
        }
    }

    /// Takes the walks since the last call, in order.
    pub fn take_walks(&mut self) -> Vec<Walk> {
        let mut walks = std::mem::take(&mut self.replay.older);
        let mut new = self
            .replay
            .walks
            .split_off(self.replay.shown.min(self.replay.walks.len()));
        if self.replay.paused.is_some() {
            // The whole action is done again after the answer.
            self.replay.shown += new.len();
        } else {
            self.replay.shown = 0;
            self.replay.walks.clear();
        }
        walks.append(&mut new);
        walks
    }

    pub(super) fn go(&mut self, todo: Todo, die: Die) {
        // What is over is not part of what may have to be done again.
        self.replay.older.append(&mut self.replay.walks);
        let older = std::mem::take(&mut self.replay.older);
        let saved = self.clone();
        self.redo(saved, todo, Vec::new(), die);
        self.replay.older = older;
    }

    fn redo(&mut self, saved: Match, todo: Todo, mut log: Vec<u32>, die: Die) {
        let shown = self.replay.shown;
        loop {
            *self = saved.clone();
            (self.replay.log, self.replay.cursor, self.replay.shown) = (log, 0, shown);
            match self.perform(todo) {
                Ok(()) => {
                    self.replay.log.clear();
                    return;
                }
                Err(Halt::Die) => {
                    log = std::mem::take(&mut self.replay.log);
                    log.push(die());
                }
                Err(Halt::Ask(ask)) => {
                    let log = std::mem::take(&mut self.replay.log);
                    self.replay.paused = Some(Box::new(Paused {
                        ask: *ask,
                        saved,
                        todo,
                        log,
                    }));
                    return;
                }
            }
        }
    }

    fn logged(&mut self) -> Option<u32> {
        let answer = self.replay.log.get(self.replay.cursor).copied();
        self.replay.cursor += usize::from(answer.is_some());
        answer
    }

    /// Rolls a die.
    pub(super) fn die(&mut self) -> Res<u32> {
        self.logged().ok_or(Halt::Die)
    }

    /// Asks a player to pick one of some choices, and returns its place.
    fn ask(&mut self, player: usize, text: String, choices: Vec<Choice>) -> Res<usize> {
        match self.logged() {
            Some(answer) => Ok(answer as usize),
            None => Err(Halt::Ask(Box::new(Ask {
                player,
                text,
                choices,
            }))),
        }
    }

    /// Asks for one of some labels, for an ability of a pawn.
    pub(super) fn pick_label(
        &mut self,
        who: Who,
        ability: AbilityRef,
        text: &str,
        labels: &[String],
    ) -> Res<usize> {
        if labels.len() <= 1 {
            return Ok(0);
        }
        let choice = |label: &String| Choice {
            label: label.clone(),
            pawn: None,
            cell: None,
            ability: None,
        };
        let text = heading(Some(ability), text);
        self.ask(who.0, text, labels.iter().map(choice).collect())
    }

    /// Asks whether to use an ability.
    pub(super) fn may(&mut self, who: Who, ability: AbilityRef, text: &str) -> Res<bool> {
        let labels = [
            match self.price(ability) {
                0 => "Yes".to_string(),
                n => format!("Yes, for {n} points"),
            },
            "No".to_string(),
        ];
        Ok(self.pick_label(who, ability, text, &labels)? == 0)
    }

    /// Asks for a number from a list. `None` for the one that means no.
    pub(super) fn pick_number(
        &mut self,
        who: Who,
        ability: AbilityRef,
        text: &str,
        numbers: &[u32],
    ) -> Res<u32> {
        let labels: Vec<String> = numbers.iter().map(u32::to_string).collect();
        let i = self.pick_label(who, ability, text, &labels)?;
        Ok(numbers.get(i).copied().unwrap_or(0))
    }

    /// Asks for a pawn. With a single one there is nothing to ask, unless it is
    /// `optional`.
    pub(super) fn pick(
        &mut self,
        who: Who,
        ability: impl Into<Option<AbilityRef>>,
        text: &str,
        pawns: &[Who],
        optional: bool,
    ) -> Res<Option<Who>> {
        if pawns.is_empty() || (!optional && pawns.len() == 1) {
            return Ok(pawns.first().copied());
        }
        let mut choices: Vec<Choice> = pawns
            .iter()
            .map(|&p| Choice {
                label: self.label(p, who.0),
                pawn: Some(p),
                cell: None,
                ability: None,
            })
            .collect();
        if optional {
            choices.push(Choice {
                label: "No".into(),
                pawn: None,
                cell: None,
                ability: None,
            });
        }
        let text = heading(ability.into(), text);
        let i = self.ask(who.0, text, choices)?;
        Ok(pawns.get(i).copied())
    }

    /// Asks for a square of the track, by its place along the ring.
    pub(super) fn pick_cell(
        &mut self,
        who: Who,
        ability: impl Into<Option<AbilityRef>>,
        text: &str,
        cells: &[usize],
    ) -> Res<Option<usize>> {
        if cells.len() <= 1 {
            return Ok(cells.first().copied());
        }
        let choice = |&cell: &usize| Choice {
            label: self.cell_name(cell),
            pawn: None,
            cell: Some(cell),
            ability: None,
        };
        let choices = cells.iter().map(choice).collect();
        let text = heading(ability.into(), text);
        let i = self.ask(who.0, text, choices)?;
        Ok(cells.get(i).copied())
    }

    /// Asks for a square, or for none.
    pub(super) fn may_pick_cell(
        &mut self,
        who: Who,
        ability: AbilityRef,
        text: &str,
        cells: &[usize],
    ) -> Res<Option<usize>> {
        if cells.is_empty() {
            return Ok(None);
        }
        let choice = |cell: Option<&usize>| Choice {
            label: cell.map_or("No".into(), |&c| self.cell_name(c)),
            pawn: None,
            cell: cell.copied(),
            ability: None,
        };
        let choices = cells.iter().map(Some).chain([None]).map(choice).collect();
        let text = heading(Some(ability), text);
        let i = self.ask(who.0, text, choices)?;
        Ok(cells.get(i).copied())
    }

    /// Asks for an ability from a list.
    pub(super) fn pick_from(
        &mut self,
        who: Who,
        ability: AbilityRef,
        text: &str,
        abilities: &[AbilityRef],
    ) -> Res<Option<AbilityRef>> {
        if abilities.is_empty() {
            return Ok(None);
        }
        let choice = |&offered: &AbilityRef| Choice {
            label: offered.name().into(),
            pawn: None,
            cell: None,
            ability: Some(offered),
        };
        let choices = abilities.iter().map(choice).collect();
        let text = heading(Some(ability), text);
        let i = self.ask(who.0, text, choices)?;
        Ok(abilities.get(i).copied())
    }
}
