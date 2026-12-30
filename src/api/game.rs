//! A local game on one machine, as the apps play it.
//!
//! The rules are in [`crate::rules`]. This module keeps the match and rolls the
//! dice for them, and [`crate::view`] turns the state into something to draw.
//!
//! The board drawing never changes, so the apps draw it once and keep it. What
//! does change, the pawns, is handed over as a small [`GameView`] after every
//! action, for the apps to draw on top. When the action moved pawns, the view
//! also lists the squares they walked, for the apps to animate. What the player
//! can do is a list of actions with their labels, so the apps know no rules.

use std::sync::{Arc, Mutex};

use crate::auto;
use crate::board::Board;
use crate::config::BoardConfig;
use crate::error::describe_build_errors;
use crate::rules::{AbilityRef, Choice, Match};
use crate::save;
#[cfg(doc)]
use crate::view::DraftView;
use crate::view::{
    abilities_of, action_of, answer_of, info_of, view_of, AbilityInfo, GameView, MatchInfo,
};

use super::dice::roll_dice;
use super::error::ParchisteError;

/// A game in progress. Every action returns the new [`GameView`].
#[derive(Debug, uniffi::Object)]
pub struct Game {
    config: BoardConfig,
    dice_sides: u32,
    state: Mutex<Match>,
}

#[uniffi::export]
impl Game {
    /// Starts a game with every pawn at home, on the board `config` describes,
    /// and without abilities.
    #[uniffi::constructor]
    pub fn new(config: BoardConfig, dice_sides: u32) -> Result<Arc<Self>, ParchisteError> {
        Self::start(&config, dice_sides, Match::new)
    }

    /// Starts a game where every team first picks an ability for each pawn:
    /// see [`GameView::draft`]. The `automatic` players, by their number from 1,
    /// play by themselves: they pick, answer and move with nobody's help, and
    /// nothing can be done for them. It cannot be changed later.
    #[uniffi::constructor]
    pub fn with_abilities(
        config: BoardConfig,
        dice_sides: u32,
        automatic: Vec<u32>,
    ) -> Result<Arc<Self>, ParchisteError> {
        let game = Self::start(&config, dice_sides, Match::with_draft)?;
        let numbers = automatic.into_iter().filter_map(|n| n.checked_sub(1));
        let mut state = game.state.lock().unwrap();
        state.automatic = numbers.map(|n| n as usize).collect();
        // They could be the first to pick.
        auto::reply(&mut state, &mut || roll_dice(dice_sides));
        drop(state);
        Ok(game)
    }

    /// Goes on with a match from what [`Game::save`] returned.
    #[uniffi::constructor]
    pub fn resume(saved: String) -> Result<Arc<Self>, ParchisteError> {
        let saved = save::read(&saved).map_err(|e| ParchisteError::Save(e.to_string()))?;
        let game = Self::start(&saved.config, saved.dice_sides, Match::new)?;
        let mut state = game.state.lock().unwrap();
        let board = Arc::clone(&state.board);
        *state = saved.state.placed_on(board);
        drop(state);
        Ok(game)
    }

    /// The whole match as text, for [`Game::resume`] to go on with it later,
    /// even in the middle of a turn, a question or the draft. `None`
    /// once the match is over: there is nothing to resume.
    pub fn save(&self) -> Option<String> {
        let state = self.state.lock().unwrap();
        save::save(&self.config, self.dice_sides, &state)
    }

    /// Every ability there is, in order, with what it costs on this board. It is
    /// always the same for a game.
    pub fn abilities(&self) -> Vec<AbilityInfo> {
        abilities_of(&self.state.lock().unwrap())
    }

    /// The variables of the match, and what the key costs each team now.
    pub fn info(&self) -> MatchInfo {
        let state = self.state.lock().unwrap();
        info_of(&self.config, self.dice_sides, &state)
    }

    /// The parameters of its board, to draw it.
    pub fn config(&self) -> BoardConfig {
        self.config.clone()
    }

    /// Gives a pawn of the [`GameView::draft`], by its index, an ability, by its
    /// name. Does nothing if someone has it already or there is none.
    pub fn pick_ability(&self, pawn: u32, ability: String) -> GameView {
        let mut state = self.state.lock().unwrap();
        let mut die = || roll_dice(self.dice_sides);
        let Some(ability) = AbilityRef::find(&ability) else {
            return self.view_of(&mut state);
        };
        if let Some(ask) = state.asking() {
            let same = |c: &Choice| c.ability == Some(ability);
            if let Some(i) = ask.choices.iter().position(same) {
                state.answer(i, &mut die);
            }
        } else {
            state.pick_ability(pawn as usize, ability, &mut die);
        }
        self.view_of(&mut state)
    }

    /// Leaves the extra ability of [`DraftView::can_skip`].
    pub fn skip_pick(&self) -> GameView {
        let mut state = self.state.lock().unwrap();
        state.skip_pick(&mut || roll_dice(self.dice_sides));
        self.view_of(&mut state)
    }

    /// Takes back the last pick of the draft that a person made, and those of the
    /// automatic players after it: see [`DraftView::can_undo`]. It can be done
    /// again, up to the first pick, but not once the match has started.
    pub fn undo_pick(&self) -> GameView {
        let mut state = self.state.lock().unwrap();
        state.undo_pick();
        self.view_of(&mut state)
    }

    pub fn view(&self) -> GameView {
        self.view_of(&mut self.state.lock().unwrap())
    }

    /// Rolls the dice for the player whose turn it is. If there is only one
    /// thing to do with the roll, it is done at once. An automatic player does
    /// one thing instead: roll, spend the roll or end the turn. Does nothing
    /// while something has to be picked.
    pub fn go_on(&self) -> GameView {
        let mut state = self.state.lock().unwrap();
        if state.is_automatic(state.turn) {
            auto::act(&mut state, &mut || roll_dice(self.dice_sides));
            return self.view_of(&mut state);
        }
        drop(state);
        self.play(roll_dice(self.dice_sides))
    }

    /// Picks a pawn of the player whose turn it is. The first click selects it,
    /// which shows where the last roll takes it and what else it can do; a
    /// second click on the same pawn moves it. It can also be selected before
    /// the roll, but only clicks after the roll count towards moving it.
    /// Does nothing if the pawn cannot be picked.
    pub fn click_pawn(&self, id: u32) -> GameView {
        let mut state = self.state.lock().unwrap();
        let count = state.pawn_count();
        let (player, pawn) = (id as usize / count, id as usize % count);
        if let Some(ask) = state.asking() {
            let same = |c: &Choice| c.pawn == Some((player, pawn));
            if let Some(i) = ask.choices.iter().position(same) {
                state.answer(i, &mut || roll_dice(self.dice_sides));
            }
        } else if player == state.turn && !state.is_automatic(player) {
            state.click(pawn, &mut || roll_dice(self.dice_sides));
        }
        self.view_of(&mut state)
    }

    /// Does one of the [`GameView::actions`], by its id. Does nothing if it is
    /// no longer possible.
    pub fn act(&self, id: String) -> GameView {
        let mut state = self.state.lock().unwrap();
        if let Some(answer) = answer_of(&id) {
            if state.asking().is_some() {
                state.answer(answer, &mut || roll_dice(self.dice_sides));
            }
        } else if let Some(action) = action_of(&id).filter(|_| !state.is_automatic(state.turn)) {
            state.act(action, &mut || roll_dice(self.dice_sides));
        }
        self.view_of(&mut state)
    }
}

impl Game {
    fn start(
        config: &BoardConfig,
        dice_sides: u32,
        first: fn(Board) -> Match,
    ) -> Result<Arc<Self>, ParchisteError> {
        let board = Board::build(config)
            .map_err(|errors| ParchisteError::Build(describe_build_errors(&errors)))?;
        Ok(Arc::new(Self {
            config: config.clone(),
            dice_sides,
            state: Mutex::new(first(board)),
        }))
    }

    /// Applies a dice result.
    fn play(&self, roll: u32) -> GameView {
        let mut state = self.state.lock().unwrap();
        state.roll(roll, &mut || roll_dice(self.dice_sides));
        self.view_of(&mut state)
    }

    /// The view of a state, with the moves since the last one, once the
    /// automatic players have answered what they were asked.
    fn view_of(&self, state: &mut Match) -> GameView {
        auto::reply(state, &mut || roll_dice(self.dice_sides));
        view_of(state, self.dice_sides)
    }
}

#[cfg(test)]
mod tests;
