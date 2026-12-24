//! Stopping an action halfway to ask a player something or to roll a die.
//!
//! An action is plain code that calls [`Match::ask`] or [`Match::die`] wherever
//! it needs an answer. If there is none yet, it returns early with `?`, and
//! once there is one the action is done again from a copy of the match made
//! before it. The answers so far are kept in a log, so the second time it goes
//! through the same steps and gets one step further.

use super::*;

/// One answer to a question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    /// The pawn it is about, which can be clicked instead.
    pub pawn: Option<Who>,
    /// The square of the track it is about, to click on it.
    pub cell: Option<usize>,
    /// The ability it is about.
    pub ability: Option<u16>,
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
pub(super) struct Paused {
    pub ask: Ask,
    pub(super) saved: Match,
    todo: Todo,
    log: Vec<u32>,
}

impl Match {
    /// The question to answer before anything else, if there is one.
    pub fn asking(&self) -> Option<&Ask> {
        self.paused.as_ref().map(|p| &p.ask)
    }

    /// Answers it, by the place of a choice in its list.
    pub fn answer(&mut self, choice: usize, die: Die) {
        if self.asking().is_none_or(|ask| choice >= ask.choices.len()) {
            return;
        }
        if let Some(paused) = self.paused.take() {
            let mut log = paused.log;
            log.push(choice as u32);
            let older = std::mem::take(&mut self.older);
            self.replay(paused.saved, paused.todo, log, die);
            self.older = older;
        }
    }

    pub(super) fn go(&mut self, todo: Todo, die: Die) {
        // What is over is not part of what may have to be done again.
        self.older.append(&mut self.walks);
        let older = std::mem::take(&mut self.older);
        let saved = self.clone();
        self.replay(saved, todo, Vec::new(), die);
        self.older = older;
    }

    fn replay(&mut self, saved: Match, todo: Todo, mut log: Vec<u32>, die: Die) {
        let shown = self.shown;
        loop {
            *self = saved.clone();
            (self.log, self.cursor, self.shown) = (log, 0, shown);
            match self.perform(todo) {
                Ok(()) => {
                    self.log.clear();
                    return;
                }
                Err(Halt::Die) => {
                    log = std::mem::take(&mut self.log);
                    log.push(die());
                }
                Err(Halt::Ask(ask)) => {
                    let log = std::mem::take(&mut self.log);
                    self.paused = Some(Box::new(Paused {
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
        let answer = self.log.get(self.cursor).copied();
        self.cursor += usize::from(answer.is_some());
        answer
    }

    /// Rolls a die.
    pub(super) fn die(&mut self) -> Res<u32> {
        let value = self.logged().ok_or(Halt::Die)?;
        self.memory.dice.push(value);
        Ok(value)
    }

    /// A number below `n`, from many dice: there are more abilities than sides.
    pub(super) fn random(&mut self, n: usize) -> Res<usize> {
        let mut seed = 7_u64;
        for _ in 0..12 {
            let die = self.logged().ok_or(Halt::Die)?;
            seed = seed.wrapping_mul(31).wrapping_add(u64::from(die));
        }
        Ok((seed % n.max(1) as u64) as usize)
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

    fn heading(&self, who: Who, id: u16, text: &str) -> String {
        let name = if id == 0 { "" } else { catalog::get(id).name };
        let colon = if id == 0 { "" } else { ": " };
        format!("Player {}, {name}{colon}{text}", who.0 + 1)
    }

    /// Asks for one of some labels, for an ability of a pawn.
    pub(super) fn pick_label(
        &mut self,
        who: Who,
        id: u16,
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
        let text = self.heading(who, id, text);
        self.ask(who.0, text, labels.iter().map(choice).collect())
    }

    /// Asks whether to use an ability.
    pub(super) fn may(&mut self, who: Who, id: u16, text: &str) -> Res<bool> {
        let labels = ["Yes".to_string(), "No".to_string()];
        Ok(self.pick_label(who, id, text, &labels)? == 0)
    }

    /// Asks for a number from a list. `None` for the one that means no.
    pub(super) fn pick_number(
        &mut self,
        who: Who,
        id: u16,
        text: &str,
        numbers: &[u32],
    ) -> Res<u32> {
        let labels: Vec<String> = numbers.iter().map(u32::to_string).collect();
        let i = self.pick_label(who, id, text, &labels)?;
        Ok(numbers.get(i).copied().unwrap_or(0))
    }

    /// Asks for a pawn. With a single one there is nothing to ask, unless it is
    /// `optional`.
    pub(super) fn pick(
        &mut self,
        who: Who,
        id: u16,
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
        let text = self.heading(who, id, text);
        let i = self.ask(who.0, text, choices)?;
        Ok(pawns.get(i).copied())
    }

    /// Asks for a square of the track, by its place along the ring.
    pub(super) fn pick_cell(
        &mut self,
        who: Who,
        id: u16,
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
        let text = self.heading(who, id, text);
        let i = self.ask(who.0, text, choices)?;
        Ok(cells.get(i).copied())
    }

    /// Asks for a square, or for none.
    pub(super) fn may_pick_cell(
        &mut self,
        who: Who,
        id: u16,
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
        let text = self.heading(who, id, text);
        let i = self.ask(who.0, text, choices)?;
        Ok(cells.get(i).copied())
    }

    /// Asks for an ability from a list.
    pub(super) fn pick_from(
        &mut self,
        who: Who,
        id: u16,
        text: &str,
        abilities: &[u16],
    ) -> Res<Option<u16>> {
        if abilities.is_empty() {
            return Ok(None);
        }
        let choice = |&ability: &u16| Choice {
            label: catalog::get(ability).name.into(),
            pawn: None,
            cell: None,
            ability: Some(ability),
        };
        let choices = abilities.iter().map(choice).collect();
        let text = self.heading(who, id, text);
        let i = self.ask(who.0, text, choices)?;
        Ok(abilities.get(i).copied())
    }
}
