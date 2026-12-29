//! A local game on one machine, as the apps show it.
//!
//! The rules are in [`crate::rules`]. This module rolls the dice for them, and
//! turns the state into something to draw.
//!
//! The board drawing never changes, so the apps draw it once and keep it. What
//! does change, the pawns, is handed over as a small [`GameView`] after every
//! action, for the apps to draw on top. When the action moved pawns, the view
//! also lists the squares they walked, for the apps to animate. What the player
//! can do is a list of actions with their labels, so the apps know no rules.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::board::{Board, CELL_SIZE, MARGIN};
use crate::config::{BoardConfig, MAX_PAWN_COUNT};
use crate::dice::roll_dice;
use crate::error::describe_build_errors;
use crate::ffi::ParchisteError;
use crate::rules::tags::{self, TagFilter};
use crate::rules::{catalog, Action, Match, Pawns, Stage, SPAWN_ROLL};

/// Time a pawn takes to hop to the next square, in milliseconds.
const HOP_MS: usize = 180;
/// Time a pawn takes to come out of home or go back to it, in milliseconds.
const FLIGHT_MS: usize = 500;
/// Time between a turn starting and its roll, in milliseconds: enough to read
/// what happened in the last one. Automatic players take it for each thing they do.
const ROLL_DELAY_MS: u32 = 1000;
/// The same after a duel, which has more to read.
const DUEL_DELAY_MS: u32 = 3500;
/// The most hops shown for one move. A longer move, from a dice with many
/// sides, is shown as this many longer hops, so it is never slow to watch.
const MAX_HOPS: usize = 15;

/// A pawn, at home or on the board, in the units of [`BoardSvg`](crate::BoardSvg)'s size
/// and measured from the drawing's top-left corner.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PawnView {
    /// What [`Game::click_pawn`] takes.
    pub id: u32,
    /// Centre of the pawn.
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// Its owner's colour, as #rrggbb.
    pub color: String,
    /// Shown on the pawn, from 1. No other pawn of the same colour has it, even
    /// when there are so many players that some share a colour.
    pub number: u32,
    /// A colour that can be read on `color`, for the number, as #rrggbb.
    pub number_color: String,
    /// Points banked on it.
    pub points: u32,
    /// true for the pawn that carries its team's key.
    pub has_key: bool,
    /// true while the last roll, or a bonus, can be spent on this pawn.
    pub movable: bool,
    /// true while a click on this pawn does something.
    pub selectable: bool,
    /// true for the pawn clicked last, until something is done or the turn ends.
    pub selected: bool,
    /// Its abilities, by [`AbilityInfo::number`]. Empty if it has none.
    pub abilities: Vec<u32>,
}

/// An ability a pawn can have, as the players read it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AbilityInfo {
    /// What [`Game::pick_ability`] takes, from 1.
    pub number: u32,
    pub name: String,
    /// The part of the rules it changes.
    pub group: String,
    pub effect: String,
    /// Its limits and costs, or empty.
    pub nerf: String,
    /// What [`search_abilities`] finds it by, from [`all_tags`].
    pub tags: Vec<String>,
}

/// Tags that answer the same question about an ability.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TagGroup {
    pub name: String,
    pub tags: Vec<String>,
}

/// A pawn waiting for an ability.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DraftPawn {
    /// What [`Game::pick_ability`] takes, from 0.
    pub index: u32,
    /// The number shown on it.
    pub number: u32,
    /// [`AbilityInfo::number`], once it has one.
    pub ability: Option<u32>,
}

/// An ability has to be picked, before the match or later. Until it is, nothing
/// else can be done.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DraftView {
    /// Who picks, from 1, and their colour.
    pub player: u32,
    pub color: String,
    /// What to do.
    pub text: String,
    /// Their pawns, or none if the ability is not for a pawn to choose.
    pub pawns: Vec<DraftPawn>,
    /// The abilities that cannot be picked, by [`AbilityInfo::number`].
    pub taken: Vec<u32>,
    /// true if the picked ability can replace the one of a pawn, or be left
    /// with [`Game::skip_pick`].
    pub can_skip: bool,
    /// true if [`Game::undo_pick`] can take back the last pick.
    pub can_undo: bool,
    /// true once the match has started: the pick answers a question.
    pub in_match: bool,
}

/// A marker on a square of the track.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TokenView {
    /// Centre of the square.
    pub x: f32,
    pub y: f32,
    /// Side of the square.
    pub size: f32,
    /// The colour of who put it there, as #rrggbb.
    pub color: String,
    /// The ability it comes from.
    pub label: String,
}

/// A square to choose by clicking on it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SquareView {
    /// What [`Game::act`] takes.
    pub id: u32,
    /// Top-left corner of the square.
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// The square where the selected pawn would land, in the units of [`PawnView`].
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TargetView {
    /// Top-left corner of the square.
    pub x: f32,
    pub y: f32,
    /// Side of the square.
    pub size: f32,
    /// The pawn's colour, as #rrggbb.
    pub color: String,
}

/// A point of the drawing, in the units of [`PawnView`].
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PathPoint {
    pub x: f32,
    pub y: f32,
}

/// How a pawn got to another place, to animate it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PawnMove {
    /// The [`PawnView::id`] of the pawn. One pawn can have several moves.
    pub id: u32,
    /// How long after the action it starts. Until then, the pawn is at the
    /// first point of its first move.
    pub delay_ms: u32,
    /// The points it hops through, from where it was to where it goes: at least
    /// two.
    pub path: Vec<PathPoint>,
    /// How long this move lasts; every hop takes the same time.
    pub duration_ms: u32,
}

/// Something the player can do besides clicking pawns, to show as a button.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionView {
    /// What [`Game::act`] takes.
    pub id: u32,
    /// What to write on the button.
    pub label: String,
}

/// Everything about a game that changes, ready to show.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct GameView {
    /// Every pawn, by [`PawnView::id`].
    pub pawns: Vec<PawnView>,
    /// The pawns moved by the action that returned this view, one after another.
    pub moves: Vec<PawnMove>,
    /// What can be done now: with the selected pawn, and between pawns that
    /// share a square.
    pub actions: Vec<ActionView>,
    /// Where the last roll, or a bonus, takes the selected pawn, while it waits to move.
    pub target: Option<TargetView>,
    /// The markers of the abilities.
    pub tokens: Vec<TokenView>,
    /// The squares to choose from, when a question is about squares.
    pub squares: Vec<SquareView>,
    /// The ability to pick now. While there is one, the apps show the screen to
    /// pick it instead of the board.
    pub draft: Option<DraftView>,
    /// The colour of the player who has to do something: the one whose turn it
    /// is, one who is asked something, or the winner once the game is over, as
    /// #rrggbb. When a turn starts and the dice is about to roll by itself, it
    /// is still that of the last player, so that it changes with the roll.
    pub turn_color: String,
    /// The last roll, or `None` before the first and while a player has
    /// something to do before their own.
    pub roll: Option<u32>,
    /// The same two while the pawns in `moves` are on their way: who moved them.
    pub moving_color: String,
    pub moving_roll: Option<u32>,
    /// true when the apps have to call [`Game::go_on`], `delay_ms` after showing
    /// this view and the moves in it: to roll, or for an automatic player to do
    /// something. false while a player has to choose, once the game is over, and
    /// if no roll can ever bring a pawn out.
    pub goes_on: bool,
    /// How long to wait before that: enough to see what happened.
    pub delay_ms: u32,
    /// What the player has to do, or who won, in a few words. Empty when there
    /// is nothing to do or an automatic player does it.
    pub message: String,
}

/// A variable of the match that is decided before it and never changes.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MatchVariable {
    pub name: String,
    pub value: String,
}

/// What the next key costs a team now.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TeamKeyPrice {
    /// The team, from 1, and its colour, as #rrggbb.
    pub player: u32,
    pub color: String,
    /// One price, or one for each pawn if their abilities make them different.
    pub price: String,
}

/// The variables of a match, for the players to check.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MatchInfo {
    /// The points that make a key on this board, without abilities.
    pub key_price: u32,
    pub variables: Vec<MatchVariable>,
    pub teams: Vec<TeamKeyPrice>,
}

/// The format of [`Game::save`], and the rules it is about. A match saved with
/// another number cannot be resumed: add one when a field of the state changes
/// what it means, or an ability changes its number or is deleted.
const SAVE_VERSION: u32 = 6;

/// Only the version of a saved match, to check it before reading the rest.
#[derive(Deserialize)]
struct SavedVersion {
    version: u32,
}

/// A saved match. `S` is a [`Match`], or a reference to one.
#[derive(Serialize, Deserialize)]
struct Saved<S> {
    version: u32,
    config: BoardConfig,
    dice_sides: u32,
    state: S,
}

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
        state.auto_reply(&mut || roll_dice(dice_sides));
        drop(state);
        Ok(game)
    }

    /// Goes on with a match from what [`Game::save`] returned.
    #[uniffi::constructor]
    pub fn resume(saved: String) -> Result<Arc<Self>, ParchisteError> {
        let unreadable = |_| ParchisteError::Save("The saved match is damaged.".into());
        let SavedVersion { version } = serde_json::from_str(&saved).map_err(unreadable)?;
        if version != SAVE_VERSION {
            return Err(ParchisteError::Save(
                "The match was saved by another version of the app.".into(),
            ));
        }
        let saved: Saved<Match> = serde_json::from_str(&saved).map_err(unreadable)?;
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
        if state.stage == Stage::Over {
            return None;
        }
        let saved = Saved {
            version: SAVE_VERSION,
            config: self.config.clone(),
            dice_sides: self.dice_sides,
            state: &*state,
        };
        Some(serde_json::to_string(&saved).expect("a match can always be written"))
    }

    /// Every ability there is, in order, with what it costs on this board. It is
    /// always the same for a game.
    pub fn abilities(&self) -> Vec<AbilityInfo> {
        let state = self.state.lock().unwrap();
        let info = |number: u16| {
            let ability = catalog::get(number);
            AbilityInfo {
                number: number.into(),
                name: ability.name.into(),
                group: catalog::GROUPS[ability.group - 1].into(),
                effect: state.effect_text(number),
                nerf: state.nerf_text(number),
                tags: ability.tags.iter().map(|&t| t.into()).collect(),
            }
        };
        catalog::numbers().map(info).collect()
    }

    /// The variables of the match, and what the key costs each team now.
    pub fn info(&self) -> MatchInfo {
        let state = self.state.lock().unwrap();
        MatchInfo {
            key_price: state.key_points(),
            variables: variables_of(&self.config, self.dice_sides, &state),
            teams: (0..state.pawns.len())
                .map(|player| TeamKeyPrice {
                    player: player as u32 + 1,
                    color: Board::player_color(player).into(),
                    price: key_price_of(&state, player),
                })
                .collect(),
        }
    }

    /// The parameters of its board, to draw it.
    pub fn config(&self) -> BoardConfig {
        self.config.clone()
    }

    /// Gives a pawn of the [`GameView::draft`], by its index, an ability, by its
    /// number. Does nothing if someone has it already.
    pub fn pick_ability(&self, pawn: u32, ability: u32) -> GameView {
        let mut state = self.state.lock().unwrap();
        let mut die = || roll_dice(self.dice_sides);
        let ability = u16::try_from(ability).unwrap_or(0);
        if let Some(ask) = state.asking() {
            let same = |c: &crate::rules::Choice| c.ability == Some(ability);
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
            state.auto_act(&mut || roll_dice(self.dice_sides));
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
            let same = |c: &crate::rules::Choice| c.pawn == Some((player, pawn));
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
    pub fn act(&self, id: u32) -> GameView {
        let mut state = self.state.lock().unwrap();
        if let Some(answer) = id.checked_sub(FIRST_ANSWER) {
            if state.asking().is_some() {
                state.answer(answer as usize, &mut || roll_dice(self.dice_sides));
            }
        } else if let Some(action) = action_of(id).filter(|_| !state.is_automatic(state.turn)) {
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
        state.auto_reply(&mut || roll_dice(self.dice_sides));
        let moves = moves_of(state);
        let places = places(&state.board, &state.pawns);
        let mut pawns = Vec::with_capacity(places.len());
        let asked: Option<Vec<_>> = state
            .asking()
            .map(|ask| ask.choices.iter().filter_map(|c| c.pawn).collect());
        let to_act = state.to_act();
        let by_hand = !state.is_automatic(to_act);
        for (i, (point, radius)) in places.into_iter().enumerate() {
            let (player, pawn) = (i / state.pawn_count(), i % state.pawn_count());
            let on_turn = player == state.turn;
            let color = Board::player_color(player);
            let on_board = state.pawns[player][pawn];
            pawns.push(PawnView {
                id: i as u32,
                x: point.x,
                y: point.y,
                radius,
                color: color.into(),
                number: state.number(player, pawn) as u32,
                number_color: readable_on(color).into(),
                points: on_board.points,
                has_key: on_board.has_key,
                movable: match &asked {
                    Some(asked) => asked.contains(&(player, pawn)),
                    None => on_turn && by_hand && !state.options_of(pawn).is_empty(),
                },
                selectable: match &asked {
                    Some(asked) => asked.contains(&(player, pawn)),
                    None => on_turn && by_hand && state.is_selectable(pawn),
                },
                selected: asked.is_none() && on_turn && state.selected == Some(pawn),
                abilities: {
                    let kit = state.kit((player, pawn)).iter();
                    kit.map(|&id| u32::from(id)).collect()
                },
            });
        }
        let can_ever_spawn = self.dice_sides >= SPAWN_ROLL;
        let goes_on = can_ever_spawn
            && state.asking().is_none()
            && match state.stage {
                Stage::Draft | Stage::Over => false,
                _ if !by_hand => true,
                stage => stage == Stage::Roll && !state.may_wait(),
            };
        let (shown, roll) = state.shown_resting(goes_on);
        let (mover, moving_roll) = state.shown_moving();
        GameView {
            pawns,
            moves,
            actions: if by_hand {
                actions_of(state)
            } else {
                Vec::new()
            },
            target: target_of(state),
            tokens: tokens_of(state),
            squares: squares_of(state),
            draft: draft_of(state),
            turn_color: Board::player_color(shown).into(),
            roll,
            moving_color: Board::player_color(mover).into(),
            moving_roll,
            goes_on,
            delay_ms: if state.dueled {
                DUEL_DELAY_MS
            } else {
                ROLL_DELAY_MS
            },
            message: if can_ever_spawn {
                state.message()
            } else {
                format!("No {SPAWN_ROLL} on this dice: no pawn can come out")
            },
        }
    }
}

/// Ids from here on answer a question, by the place of the choice.
const FIRST_ANSWER: u32 = 4_000_000_000;
/// Ids of [`Action::Use`] start here, and those of [`Action::Step`] after the
/// plain actions.
const FIRST_USE: u32 = 3_900_000_000;
const FIRST_STEP: u32 = 1000;
/// More than the abilities there are.
const ABILITIES: u32 = 1024;

/// The number the apps know an action by. It says what the action is, so one
/// from an old view never does something else.
fn action_id(action: Action) -> u32 {
    let pawns = MAX_PAWN_COUNT as u32;
    let (kind, a, b) = match action {
        Action::Move(pawn) => (0, pawn, 0),
        Action::Bank(pawn) => (1, pawn, 0),
        Action::Pass(to) => (2, to, 0),
        Action::Give { from, to } => (3, from, to),
        Action::Continue => (4, 0, 0),
        Action::Roll => (5, 0, 0),
        // The largest board has 150 000 squares, so this fits.
        Action::Step { pawn, ability, to } => {
            let step = (to as u32 * ABILITIES + u32::from(ability)) * pawns + pawn as u32;
            return FIRST_STEP + step;
        }
        Action::Use { pawn, ability } => {
            return FIRST_USE + u32::from(ability) * pawns + pawn as u32;
        }
    };
    ((kind * MAX_PAWN_COUNT + a) * MAX_PAWN_COUNT + b) as u32
}

/// The action with an [`action_id`], possible or not.
fn action_of(id: u32) -> Option<Action> {
    let pawns = MAX_PAWN_COUNT as u32;
    if let Some(id) = id.checked_sub(FIRST_USE) {
        return Some(Action::Use {
            pawn: (id % pawns) as usize,
            ability: u16::try_from(id / pawns).ok()?,
        });
    }
    if let Some(id) = id.checked_sub(FIRST_STEP) {
        let step = id / pawns;
        return Some(Action::Step {
            pawn: (id % pawns) as usize,
            ability: (step % ABILITIES) as u16,
            to: (step / ABILITIES) as usize,
        });
    }
    let id = id as usize;
    let (from, to) = (id / MAX_PAWN_COUNT % MAX_PAWN_COUNT, id % MAX_PAWN_COUNT);
    match id / (MAX_PAWN_COUNT * MAX_PAWN_COUNT) {
        0 => Some(Action::Move(from)),
        1 => Some(Action::Bank(from)),
        2 => Some(Action::Pass(from)),
        3 => Some(Action::Give { from, to }),
        4 => Some(Action::Continue),
        5 => Some(Action::Roll),
        _ => None,
    }
}

/// What was chosen on the start screen, with its names, and what comes from it.
fn variables_of(config: &BoardConfig, dice_sides: u32, state: &Match) -> Vec<MatchVariable> {
    let entry = config.track_length - 1;
    let start = match config.start_offset.unwrap_or(entry) {
        start if start == entry => format!("{start} (entry)"),
        start => start.to_string(),
    };
    let gaps: Vec<String> = config.safe_gap_pattern.iter().map(u32::to_string).collect();
    let goal_is_cell = if config.goal_is_cell { "yes" } else { "no" };
    [
        ("Players", config.player_count.to_string()),
        ("Pawns per team", config.pawn_count.to_string()),
        ("Dice sides", dice_sides.to_string()),
        ("Track length", config.track_length.to_string()),
        ("Hallway length", config.hallway_length.to_string()),
        ("Start offset", start),
        ("Safe gaps", gaps.join(", ")),
        ("Goal is cell", goal_is_cell.into()),
        (
            "Steps from start to goal",
            state.board.trip_length().to_string(),
        ),
    ]
    .map(|(name, value)| MatchVariable {
        name: name.into(),
        value,
    })
    .into()
}

/// What the next key costs a team: one number if it is the same for every pawn.
fn key_price_of(state: &Match, player: usize) -> String {
    let costs: Vec<u32> = (0..state.pawn_count())
        .map(|pawn| state.key_cost((player, pawn)))
        .collect();
    if costs.iter().all(|cost| *cost == costs[0]) {
        return costs[0].to_string();
    }
    let each = costs.iter().enumerate();
    let each = each.map(|(pawn, cost)| format!("pawn {}: {cost}", state.number(player, pawn)));
    each.collect::<Vec<_>>().join(", ")
}

/// The markers on the board.
fn tokens_of(state: &Match) -> Vec<TokenView> {
    let view = |token: &crate::rules::Token| {
        let (column, row) = state.board.track_square(token.cell);
        let center = point_at(&state.board, column as f32 + 0.5, row as f32 + 0.5);
        TokenView {
            x: center.x,
            y: center.y,
            size: CELL_SIZE as f32,
            color: Board::player_color(token.by.0).into(),
            label: token.name().into(),
        }
    };
    state.tokens.iter().map(view).collect()
}

/// The squares a question is about.
fn squares_of(state: &Match) -> Vec<SquareView> {
    let choices = state.asking().map_or(&[][..], |ask| &ask.choices);
    let numbered = (FIRST_ANSWER..).zip(choices);
    let view = |(id, choice): (u32, &crate::rules::Choice)| {
        let (column, row) = state.board.track_square(choice.cell?);
        let corner = point_at(&state.board, column as f32, row as f32);
        Some(SquareView {
            id,
            x: corner.x,
            y: corner.y,
            size: CELL_SIZE as f32,
        })
    };
    numbered.filter_map(view).collect()
}

/// The ability to pick, in the draft or because one lets a player do it.
fn draft_of(state: &Match) -> Option<DraftView> {
    let all = catalog::numbers();
    if let Some(ask) = state.asking() {
        let offered: std::collections::BTreeSet<u16> =
            ask.choices.iter().filter_map(|c| c.ability).collect();
        return (!offered.is_empty()).then(|| DraftView {
            player: ask.player as u32 + 1,
            color: Board::player_color(ask.player).into(),
            text: ask.text.clone(),
            pawns: Vec::new(),
            taken: all
                .filter(|id| !offered.contains(id))
                .map(u32::from)
                .collect(),
            can_skip: false,
            can_undo: false,
            in_match: true,
        });
    }
    if state.stage != Stage::Draft {
        return None;
    }
    let player = state.draft.player();
    let can_skip = state.is_spare_pick();
    let text = if state.draft.is_banning() {
        "ban one ability: nobody can pick it"
    } else if can_skip {
        "pick one more ability to replace another, or leave it"
    } else {
        "pick an ability for one of your pawns"
    };
    let pawns = (0..state.pawn_count()).map(|pawn| DraftPawn {
        index: pawn as u32,
        number: state.number(player, pawn) as u32,
        ability: state.kit((player, pawn)).first().map(|&id| u32::from(id)),
    });
    Some(DraftView {
        player: player as u32 + 1,
        color: Board::player_color(player).into(),
        text: format!("Player {}, {text}", player + 1),
        pawns: if state.draft.is_banning() {
            Vec::new()
        } else {
            pawns.collect()
        },
        taken: state.draft.taken().map(u32::from).collect(),
        can_skip,
        can_undo: state.can_undo_pick(),
        in_match: false,
    })
}

/// Every tag an ability can have, by what it is about.
#[uniffi::export]
pub fn all_tags() -> Vec<TagGroup> {
    let group = |&(name, tags): &(&str, &[&str])| TagGroup {
        name: name.into(),
        tags: tags.iter().map(|&t| t.into()).collect(),
    };
    tags::DIMENSIONS.iter().map(group).collect()
}

/// The abilities, by [`AbilityInfo::number`], with every word of `text` in
/// their texts or tags, that every one of the `filters` accepts. The apps make
/// one filter for each group of [`all_tags`] with any tag chosen.
#[uniffi::export]
pub fn search_abilities(text: String, filters: Vec<TagFilter>) -> Vec<u32> {
    let found = tags::search(&text, &filters);
    found.into_iter().map(u32::from).collect()
}

/// The buttons to show.
fn actions_of(state: &Match) -> Vec<ActionView> {
    if let Some(ask) = state.asking() {
        // Squares are clicked on the board, and abilities have their screen.
        let numbered = (FIRST_ANSWER..).zip(&ask.choices);
        let shown = numbered.filter(|(_, c)| c.cell.is_none() && c.ability.is_none());
        let view = |(id, choice): (u32, &crate::rules::Choice)| ActionView {
            id,
            label: choice.label.clone(),
        };
        return shown.map(view).collect();
    }
    let mut actions = state
        .selected
        .map_or_else(Vec::new, |p| state.options_of(p));
    actions.extend(state.extras());
    if state.may_wait() {
        actions.push(Action::Roll);
    }
    if state.can_continue() {
        actions.push(Action::Continue);
    }
    let view = |action| ActionView {
        id: action_id(action),
        label: label_of(state, action),
    };
    actions.into_iter().map(view).collect()
}

fn label_of(state: &Match, action: Action) -> String {
    let name = |pawn| state.number(state.turn, pawn);
    let value = match state.stage {
        Stage::Spend { value, .. } => value,
        _ => 0,
    };
    // What it is worth: a 6 can be a 7.
    let worth = match state.stage {
        Stage::Spend { bonus: false, .. } => state.roll_worth(state.turn, value),
        _ => value,
    };
    match action {
        Action::Move(_) => format!("Move {worth}"),
        Action::Bank(pawn) => {
            let who = (state.turn, pawn);
            let points = state.team()[pawn].points.saturating_add(worth);
            let cost = state.key_cost(who);
            if points >= cost && state.waits_for_lap(who) {
                format!(
                    "Bank {worth} ({}/{cost}: the key needs a full lap)",
                    cost - 1
                )
            } else if points >= cost {
                format!("Bank {worth}: build the key")
            } else {
                format!("Bank {worth} ({points}/{cost})")
            }
        }
        Action::Pass(to) => {
            let duels = match state.pass_duels(to, value).map_or(0, |foes| foes.len()) {
                0 => "no duels".into(),
                1 => "1 duel".into(),
                n => format!("{n} duels"),
            };
            format!("Pass the key to {} ({duels})", name(to))
        }
        Action::Give { from, to } if state.team()[from].has_key => {
            format!("Give the key: {} → {}", name(from), name(to))
        }
        Action::Give { from, to } => {
            let points = state.team()[from].points;
            format!("Give {points} points: {} → {}", name(from), name(to))
        }
        Action::Roll => "Roll".into(),
        Action::Step { pawn, ability, to } => {
            let name = catalog::get(ability).name;
            let from = state.team()[pawn].progress.unwrap_or(0);
            let steps = to.abs_diff(from);
            let way = if to < from { "back " } else { "" };
            if steps < 2 * CELL_SIZE {
                format!("{name}: move {way}{steps}")
            } else {
                format!("{name}: move")
            }
        }
        Action::Use { pawn, ability: 0 } => format!("Bring out {}", name(pawn)),
        Action::Use { pawn, ability } => {
            let ability_name = catalog::get(ability).name;
            match state.cost_to_use(ability) {
                0 => format!("{ability_name} ({})", name(pawn)),
                n => format!("{ability_name} ({}, {n} points)", name(pawn)),
            }
        }
        Action::Continue if state.stage == Stage::End => "End turn".into(),
        Action::Continue => "Go on".into(),
    }
}

/// Where the pending roll or bonus takes the selected pawn.
fn target_of(state: &Match) -> Option<TargetView> {
    let progress = state.destination(state.selected?)?;
    let (column, row) = state.board.cell_at(state.turn, progress)?;
    let corner = point_at(&state.board, column as f32, row as f32);
    Some(TargetView {
        x: corner.x,
        y: corner.y,
        size: CELL_SIZE as f32,
        color: Board::player_color(state.turn).into(),
    })
}

/// Takes what moved since the last view, as moves one after another, each from
/// where its pawn was drawn to where it is drawn next.
fn moves_of(state: &mut Match) -> Vec<PawnMove> {
    let mut delay_ms = 0;
    let walks = state.take_walks();
    let board = &state.board;
    let to_move = |walk: crate::rules::Walk| {
        let id = walk.player * board.pawn_count() + walk.pawn;
        let mut path = vec![places(board, &walk.before)[id].0];
        let steps = walk.path.len();
        let hops = steps.min(MAX_HOPS);
        path.extend((1..hops).filter_map(|hop| {
            let progress = walk.path[steps * hop / hops - 1];
            let (column, row) = board.cell_at(walk.player, progress)?;
            Some(point_at(board, column as f32 + 0.5, row as f32 + 0.5))
        }));
        path.push(places(board, &walk.after)[id].0);
        let hop_ms = if steps == 0 { FLIGHT_MS } else { HOP_MS };
        let duration_ms = ((path.len() - 1) * hop_ms) as u32;
        let started = delay_ms;
        delay_ms += duration_ms;
        PawnMove {
            id: id as u32,
            delay_ms: started,
            path,
            duration_ms,
        }
    };
    walks.into_iter().map(to_move).collect()
}

/// Centre and radius of every pawn, by [`PawnView::id`].
fn places(board: &Board, pawns: &Pawns) -> Vec<(PathPoint, f32)> {
    // Every pawn: its owner, its number and its square, if not at home.
    let mut placed = Vec::new();
    for (player, team) in pawns.iter().enumerate() {
        for (pawn, on_board) in team.iter().enumerate() {
            let cell = on_board.progress.and_then(|p| board.cell_at(player, p));
            placed.push((player, pawn, cell));
        }
    }
    let numbered = placed.iter().enumerate();
    let places = numbered.map(|(i, &(player, pawn, cell))| {
        let (point, radius) = if let Some((column, row)) = cell {
            let sharing = placed.iter().filter(|p| p.2 == cell).count();
            let slot = placed[..i].iter().filter(|p| p.2 == cell).count();
            let (dx, dy, radius) = place_in_cell(slot, sharing);
            (point_at(board, column as f32 + dx, row as f32 + dy), radius)
        } else {
            // Home is left of the track, with a place for each pawn.
            let (dx, dy, radius) = place_in_cell(0, 1);
            let column = pawn as f32 - board.home_length() as f32;
            (point_at(board, column + dx, player as f32 + dy), radius)
        };
        (point, radius * CELL_SIZE as f32)
    });
    places.collect()
}

/// The point of the drawing at a column and row, in squares from the top-left
/// corner of the track. The columns of the homes are negative.
fn point_at(board: &Board, column: f32, row: f32) -> PathPoint {
    let (side, margin) = (CELL_SIZE as f32, MARGIN as f32);
    PathPoint {
        x: margin + (board.home_length() as f32 + column) * side,
        y: margin + row * side,
    }
}

/// Near-black or white, whichever is easier to read on a colour, by how bright
/// the eye sees it.
fn readable_on(color: &str) -> &'static str {
    let rgb = u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0);
    let (r, g, b) = (rgb >> 16 & 0xff, rgb >> 8 & 0xff, rgb & 0xff);
    if r * 299 + g * 587 + b * 114 > 150_000 {
        "#212121"
    } else {
        "#ffffff"
    }
}

/// Centre and radius of a pawn that shares its square with others, as
/// fractions of the square's side: alone in the middle, or in the smallest
/// grid that holds them all, filled row by row.
fn place_in_cell(slot: usize, sharing: usize) -> (f32, f32, f32) {
    if sharing <= 1 {
        return (0.5, 0.5, 0.36);
    }
    let columns = (1..).find(|c| c * c >= sharing).unwrap_or(sharing);
    let rows = sharing.div_ceil(columns);
    let step = 1.0 / columns as f32;
    let (column, row) = ((slot % columns) as f32, (slot / columns) as f32);
    (
        (column + 0.5) * step,
        0.5 + (row + 0.5 - rows as f32 / 2.0) * step,
        0.4 * step,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Pawn, PAWN_COUNT};

    const HOME: [Option<usize>; PAWN_COUNT] = [None; PAWN_COUNT];

    fn two_players() -> BoardConfig {
        BoardConfig {
            player_count: 2,
            ..BoardConfig::default()
        }
    }

    fn labels(view: &GameView) -> Vec<&str> {
        view.actions.iter().map(|a| &a.label[..]).collect()
    }

    /// Does the action with this label.
    fn press(game: &Game, label: &str) -> GameView {
        let view = game.view();
        let action = view.actions.iter().find(|a| a.label == label);
        game.act(action.unwrap_or_else(|| panic!("{:?}", labels(&view))).id)
    }

    /// Where a view shows a pawn.
    fn point_of(view: &GameView, id: usize) -> PathPoint {
        let (x, y) = (view.pawns[id].x, view.pawns[id].y);
        PathPoint { x, y }
    }

    /// Two players on the default rows: L = 17, G = 10, start on the entry, so
    /// a trip is one lap of 34 squares and 10 steps to the goal.
    fn game() -> Arc<Game> {
        Game::new(two_players(), 6).unwrap()
    }

    /// The square a point is in, which must not be in a home.
    fn cell(x: f32, y: f32) -> (usize, usize) {
        let index = |v: f32| ((v - MARGIN as f32) / CELL_SIZE as f32) as usize;
        (index(x) - PAWN_COUNT, index(y))
    }

    /// true for a pawn drawn left of the track.
    fn at_home(p: &PawnView) -> bool {
        p.x < (MARGIN + PAWN_COUNT * CELL_SIZE) as f32
    }

    /// Each pawn's id and square, without those at home.
    fn cells(view: &GameView) -> Vec<(u32, (usize, usize))> {
        let pawns = view.pawns.iter().filter(|p| !at_home(p));
        pawns.map(|p| (p.id, cell(p.x, p.y))).collect()
    }

    /// The squares the last action's pawn went through.
    fn walked(view: &GameView) -> Vec<(usize, usize)> {
        let path = &view.moves[0].path;
        path.iter().map(|p| cell(p.x, p.y)).collect()
    }

    fn movable(view: &GameView) -> Vec<u32> {
        let ids = view.pawns.iter().filter(|p| p.movable).map(|p| p.id);
        ids.collect()
    }

    fn turn(game: &Game) -> usize {
        game.state.lock().unwrap().turn
    }

    /// Puts the pawns where a test needs them, on the first player's turn.
    fn set(game: &Game, pawns: [[Option<usize>; PAWN_COUNT]; 2]) {
        let mut state = game.state.lock().unwrap();
        let board = Board::build(&two_players()).unwrap();
        *state = Match::new(board);
        for (team, places) in state.pawns.iter_mut().zip(pawns) {
            let places = places.into_iter();
            let team_of = places.map(|progress| Pawn {
                progress,
                ..Pawn::default()
            });
            *team = team_of.collect();
        }
    }

    /// The selected pawns, and the square shown as the target.
    fn preview(view: &GameView) -> (Vec<u32>, Option<(usize, usize)>) {
        let selected = view.pawns.iter().filter(|p| p.selected).map(|p| p.id);
        let target = view.target.as_ref().map(|t| cell(t.x + 1.0, t.y + 1.0));
        (selected.collect(), target)
    }

    #[test]
    fn a_pawn_moves_on_the_second_click_in_a_row() {
        let g = game();
        set(&g, [[Some(0), Some(2), None, None], HOME]);
        assert_eq!(preview(&g.play(3)), (vec![], None));
        // Each first click only shows where that pawn would go.
        assert_eq!(preview(&g.click_pawn(0)), (vec![0], Some((2, 1))));
        assert_eq!(preview(&g.click_pawn(1)), (vec![1], Some((4, 1))));
        let v = g.click_pawn(0);
        assert_eq!(preview(&v), (vec![0], Some((2, 1))));
        assert_eq!(cells(&v), [(0, (16, 0)), (1, (1, 1))]);
        assert!(v.moves.is_empty() && !v.goes_on);
        // Clicks on pawns that cannot be picked change nothing.
        for id in [2, 4, 8, u32::MAX] {
            assert_eq!(g.click_pawn(id), v);
        }
        let v = g.click_pawn(0);
        assert_eq!(cells(&v)[0], (0, (2, 1)));
        assert_eq!(v.moves[0].id, 0);
        assert_eq!(preview(&v), (vec![], None));
        assert_eq!(turn(&g), 1);
    }

    #[test]
    fn a_pawn_selected_before_the_roll_shows_its_target_after_it() {
        let g = game();
        set(&g, [[Some(0), Some(43), Some(44), Some(0)], HOME]);
        let selectable = |v: &GameView| -> Vec<u32> {
            let pawns = v.pawns.iter().filter(|p| p.selectable);
            pawns.map(|p| p.id).collect()
        };
        assert_eq!(selectable(&g.view()), [0, 1, 3]);
        // However many clicks, nothing moves without a roll.
        g.click_pawn(0);
        let v = g.click_pawn(0);
        assert_eq!(preview(&v), (vec![0], None));
        assert!(v.goes_on && v.moves.is_empty());
        assert_eq!(preview(&g.play(3)), (vec![0], Some((2, 1))));
        // Clicks from before the roll do not count: it still takes two.
        let v = g.click_pawn(0);
        assert_eq!(preview(&v), (vec![0], Some((2, 1))));
        assert!(v.moves.is_empty() && !v.goes_on);
        assert_eq!(g.click_pawn(0).moves.len(), 1);

        // The roll takes this one past the goal: it is no longer selected.
        set(&g, [[Some(0), Some(43), Some(1), None], HOME]);
        g.click_pawn(1);
        let v = g.play(3);
        assert_eq!(preview(&v), (vec![], None));
        assert_eq!(selectable(&v), [0, 2]);
    }

    #[test]
    fn the_only_pawn_that_can_move_moves_without_a_click() {
        let g = game();
        // The others are at home, at the goal or too close to it, and nobody
        // can bank in the hallway.
        set(&g, [[Some(43), Some(36), Some(44), None], HOME]);
        // Even if another one was selected before the roll.
        g.click_pawn(0);
        let v = g.play(3);
        assert_eq!(walked(&v), [(18, 0), (19, 0), (20, 0), (21, 0)]);
        assert_eq!(v.moves[0].id, 1);
        assert_eq!(preview(&v), (vec![], None));
        assert!(v.goes_on && movable(&v).is_empty());
        assert_eq!(v.message, "");
        assert_eq!(turn(&g), 1);
    }

    #[test]
    fn every_player_takes_a_turn_in_row_order() {
        let g = Game::new(BoardConfig::default(), 6).unwrap();
        for player in 0..12 {
            assert_eq!(turn(&g), player % 6);
            let v = g.play(5);
            assert_eq!(v.turn_color, Board::player_color(player % 6));
        }
        let v = g.view();
        assert_eq!((v.pawns.len(), cells(&v).len()), (24, 12));
        for p in &v.pawns {
            let player = p.id as usize / PAWN_COUNT;
            assert_eq!(p.color, Board::player_color(player));
        }
        assert_eq!(cells(&v)[2], (4, (16, 1)));
    }

    #[test]
    fn a_dice_without_a_five_is_never_rolled() {
        let goes_on = |sides| {
            let game = Game::new(BoardConfig::default(), sides).unwrap();
            game.view().goes_on
        };
        assert!(!goes_on(SPAWN_ROLL - 1));
        assert!(goes_on(SPAWN_ROLL));
    }

    #[test]
    fn only_a_five_brings_a_pawn_out() {
        let g = game();
        for (i, roll) in [1, 2, 3, 4, 1, 2].into_iter().enumerate() {
            assert_eq!(turn(&g), i % 2);
            let v = g.play(roll);
            assert!(cells(&v).is_empty() && v.goes_on, "rolled {roll}");
        }
        assert_eq!(cells(&g.play(5)), [(0, (16, 0))]);
    }

    #[test]
    fn pawns_lap_the_board_then_walk_their_own_hallway() {
        let g = game();
        let at = |p| {
            let pawns = [Some(p), None, None, None];
            set(&g, [pawns, pawns]);
            let c = cells(&g.view());
            (c[0].1, c[1].1)
        };
        assert_eq!(at(1), ((0, 1), (0, 0)));
        assert_eq!(at(17), ((16, 1), (16, 0)));
        assert_eq!(at(34), ((16, 0), (16, 1)));
        assert_eq!(at(35), ((17, 0), (17, 1)));
        assert_eq!(at(44), ((26, 0), (26, 1)));
    }

    #[test]
    fn an_early_start_still_laps_the_board() {
        let config = BoardConfig {
            start_offset: Some(4),
            ..BoardConfig::default()
        };
        let g = Game::new(config, 6).unwrap();
        assert_eq!(cells(&g.play(5)), [(0, (4, 0))]);
        let state = g.state.lock().unwrap();
        assert_eq!(state.board.trip_length(), 102 + 12 + 10);
        assert_eq!(state.board.cell_at(0, 13), Some((0, 1)));
        assert_eq!(state.board.cell_at(0, 115), Some((17, 0)));
    }

    #[test]
    fn a_pawn_coming_out_goes_from_home_to_its_start() {
        let g = game();
        let before = g.view();
        let v = g.play(5);
        let moved = &v.moves[0];
        assert_eq!((moved.id, moved.duration_ms), (0, FLIGHT_MS as u32));
        assert_eq!(moved.path, [point_of(&before, 0), point_of(&v, 0)]);
        assert!(at_home(&before.pawns[0]) && !at_home(&v.pawns[0]));
    }

    #[test]
    fn pawns_at_home_wait_in_their_own_row() {
        let v = game().view();
        assert_eq!(v.pawns.len(), 2 * PAWN_COUNT);
        for (i, p) in v.pawns.iter().enumerate() {
            let (player, pawn) = (i / PAWN_COUNT, i % PAWN_COUNT);
            let middle = |square: usize| (MARGIN + square * CELL_SIZE + CELL_SIZE / 2) as f32;
            assert_eq!(p.id, i as u32);
            assert_eq!((p.x, p.y), (middle(pawn), middle(player)));
            assert!(at_home(p) && !p.movable);
        }
    }

    #[test]
    fn every_team_has_the_pawns_the_config_says() {
        for pawn_count in 1..=MAX_PAWN_COUNT {
            let config = BoardConfig {
                pawn_count: pawn_count as u32,
                ..two_players()
            };
            let v = Game::new(config.clone(), 6).unwrap().view();
            assert_eq!(v.pawns.len(), 2 * pawn_count);
            for (i, p) in v.pawns.iter().enumerate() {
                let (player, pawn) = (i / pawn_count, i % pawn_count);
                assert_eq!(p.number, pawn as u32 + 1);
                let middle = |square: usize| (MARGIN + square * CELL_SIZE + CELL_SIZE / 2) as f32;
                assert_eq!((p.x, p.y), (middle(pawn), middle(player)));
            }
            let draft = Game::with_abilities(config, 6, vec![])
                .unwrap()
                .view()
                .draft;
            assert_eq!(draft.unwrap().pawns.len(), pawn_count);
        }
    }

    #[test]
    fn actions_of_the_last_pawn_keep_their_id() {
        let pawn = MAX_PAWN_COUNT - 1;
        let ability = catalog::COUNT as u16;
        // The end of the longest trip on the largest board.
        let to = 170_000;
        for action in [
            Action::Move(pawn),
            Action::Bank(pawn),
            Action::Pass(pawn),
            Action::Give { from: pawn, to: 0 },
            Action::Give { from: 0, to: pawn },
            Action::Continue,
            Action::Roll,
            Action::Step { pawn, ability, to },
            Action::Use { pawn, ability },
        ] {
            assert_eq!(action_of(action_id(action)), Some(action));
        }
        let last = action_id(Action::Use { pawn, ability });
        assert!(last < FIRST_ANSWER);
        assert!(action_id(Action::Step { pawn, ability, to }) < FIRST_USE);
    }

    #[test]
    fn color_and_number_tell_every_pawn_apart() {
        let numbers = |view: &GameView| -> Vec<u32> {
            let pawns = view.pawns.iter();
            pawns.map(|p| p.number).collect()
        };
        assert_eq!(numbers(&game().view()), [1, 2, 3, 4, 1, 2, 3, 4]);

        // More players than colours.
        let g = game();
        g.state.lock().unwrap().pawns = vec![vec![Pawn::default(); PAWN_COUNT]; 40];
        let v = g.view();
        let labels: std::collections::HashSet<_> =
            v.pawns.iter().map(|p| (&p.color, p.number)).collect();
        assert_eq!(labels.len(), 40 * PAWN_COUNT);
    }

    #[test]
    fn numbers_are_dark_on_light_colors_and_white_on_dark_ones() {
        assert_eq!(readable_on("#fdd835"), "#212121");
        assert_eq!(readable_on("#8e24aa"), "#ffffff");
    }

    #[test]
    fn a_long_move_has_a_short_path() {
        let g = Game::new(BoardConfig::default(), 100).unwrap();
        g.state.lock().unwrap().pawns[0][0].progress = Some(0);
        g.play(100);
        let v = g.act(action_id(Action::Move(0)));
        assert_eq!(walked(&v).len(), MAX_HOPS + 1);
        assert_eq!(walked(&v).last(), Some(&cells(&v)[0].1));
    }

    #[test]
    fn pawns_sharing_a_square_stay_inside_it_and_do_not_overlap() {
        for sharing in 1..=60 {
            let spots: Vec<_> = (0..sharing).map(|i| place_in_cell(i, sharing)).collect();
            for (i, a) in spots.iter().enumerate() {
                for v in [a.0, a.1] {
                    assert!(v - a.2 >= 0.0 && v + a.2 <= 1.0, "{sharing} pawns");
                }
                for b in &spots[..i] {
                    assert!((a.0 - b.0).hypot(a.1 - b.1) >= a.2 + b.2, "{sharing} pawns");
                }
            }
        }
        // Pawns of different players share squares too.
        let g = game();
        set(
            &g,
            [[Some(17), None, None, None], [Some(0), None, None, None]],
        );
        let v = g.view();
        assert_eq!(cells(&v), [(0, (16, 1)), (4, (16, 1))]);
        assert_ne!(v.pawns[0].x, v.pawns[4].x);
    }

    #[test]
    fn a_huge_roll_does_not_overflow() {
        let g = Game::new(BoardConfig::default(), u32::MAX).unwrap();
        g.play(5);
        for _ in 1..6 {
            g.play(1);
        }
        g.play(u32::MAX);
        let v = g.act(action_id(Action::Move(0)));
        assert!(v.goes_on && v.moves[0].path.len() == MAX_HOPS + 1);
    }

    #[test]
    fn a_selected_pawn_offers_what_the_roll_can_do() {
        let g = game();
        set(&g, [[Some(1), Some(3), Some(36), None], HOME]);
        g.state.lock().unwrap().pawns[0][1].points = 12;
        g.play(4);
        // Before a full lap it cannot build the key.
        assert_eq!(
            labels(&g.click_pawn(1)),
            ["Move 4", "Bank 4 (14/15: the key needs a full lap)"]
        );
        set(&g, [[Some(1), Some(3), Some(36), None], HOME]);
        {
            let mut state = g.state.lock().unwrap();
            state.pawns[0][1].points = 12;
            state.pawns[0][1].lapped = true;
        }
        let v = g.play(4);
        assert_eq!(movable(&v), [0, 1, 2]);
        assert!(v.actions.is_empty());
        assert_eq!(v.message, "Pick a pawn");
        assert_eq!(labels(&g.click_pawn(0)), ["Move 4", "Bank 4 (4/15)"]);
        let v = g.click_pawn(2);
        assert_eq!(labels(&v), ["Move 4"]);
        assert_eq!(v.message, "Pick an action");
        assert_eq!(
            labels(&g.click_pawn(1)),
            ["Move 4", "Bank 4: build the key"]
        );
        let v = press(&g, "Bank 4: build the key");
        assert!(v.pawns[1].has_key && v.moves.is_empty() && v.goes_on);
        assert_eq!(v.message, "");
    }

    #[test]
    fn the_carrier_offers_passes_and_gifts() {
        let g = game();
        set(
            &g,
            [
                [Some(1), Some(1), Some(4), None],
                [Some(20), None, None, None],
            ],
        );
        g.state.lock().unwrap().pawns[0][0].has_key = true;
        assert_eq!(labels(&g.play(3)), ["Give the key: 1 → 2"]);
        assert_eq!(
            labels(&g.click_pawn(0)),
            [
                "Move 3",
                "Pass the key to 3 (1 duel)",
                "Give the key: 1 → 2"
            ]
        );
        let v = press(&g, "Pass the key to 3 (1 duel)");
        assert_eq!(v.delay_ms, DUEL_DELAY_MS);
        assert!(!v.pawns[0].has_key);
    }

    #[test]
    fn an_action_that_is_not_possible_changes_nothing() {
        let g = game();
        set(&g, [[Some(1), Some(3), None, None], HOME]);
        let v = g.play(4);
        for id in (0..100).filter(|&id| {
            !matches!(
                action_of(id),
                Some(Action::Move(0 | 1) | Action::Bank(0 | 1))
            )
        }) {
            assert_eq!(g.act(id), v);
        }
        assert_eq!(g.act(u32::MAX), v);
    }

    #[test]
    fn every_action_has_its_own_id() {
        for id in 0..100 {
            if let Some(action) = action_of(id) {
                assert_eq!(action_of(action_id(action)), Some(action));
            }
        }
        let give = Action::Give { from: 2, to: 1 };
        assert_eq!(action_of(action_id(give)), Some(give));
        assert_eq!(
            action_of(action_id(Action::Continue)),
            Some(Action::Continue)
        );
    }

    #[test]
    fn a_captured_pawn_flies_home_once_its_captor_arrives() {
        let g = game();
        set(
            &g,
            [[Some(1), None, None, None], [Some(20), None, None, None]],
        );
        let before = g.play(2);
        g.click_pawn(0);
        let v = g.click_pawn(0);
        // The move, the capture, and the 20, which only one pawn can move.
        let ids: Vec<u32> = v.moves.iter().map(|m| m.id).collect();
        assert_eq!(ids, [0, 4, 0]);
        let mut time = 0;
        for m in &v.moves {
            assert_eq!(m.delay_ms, time);
            time += m.duration_ms;
        }
        assert_eq!(walked(&v), [(0, 1), (1, 1), (2, 1)]);
        assert_eq!(v.moves[0].path[0], point_of(&before, 0));
        assert_eq!(v.moves[1].path[1], point_of(&v, 4));
        assert_eq!(v.moves[2].path.last(), Some(&point_of(&v, 0)));
        assert!(at_home(&v.pawns[4]));
        assert!(g.view().moves.is_empty());
    }

    /// A game where the teams have picked `ids`, in order.
    fn drafted(ids: &[u32]) -> Arc<Game> {
        let game = Game::with_abilities(two_players(), 6, vec![]).unwrap();
        for &id in ids {
            let draft = game.view().draft.unwrap();
            let pawn = draft.pawns.iter().find(|p| p.ability.is_none()).unwrap();
            game.pick_ability(pawn.index, id);
        }
        game
    }

    #[test]
    fn every_team_picks_before_the_match() {
        let game = Game::with_abilities(BoardConfig::default(), 6, vec![]).unwrap();
        let picks = game.view().pawns.len() as u32;
        let mut players = Vec::new();
        // Plain ones, that change nothing in the draft.
        let plain: Vec<u32> = (41..)
            .filter(|&id| catalog::exists(id as u16))
            .take(picks as usize)
            .collect();
        for (i, &id) in plain.iter().enumerate() {
            let view = game.view();
            assert!(!view.goes_on && view.actions.is_empty());
            let draft = view.draft.unwrap();
            players.push(draft.player);
            assert_eq!(draft.taken, plain[..i]);
            let pawn = draft.pawns.iter().find(|p| p.ability.is_none()).unwrap();
            if i > 0 {
                // It is taken: nothing happens.
                assert_eq!(game.pick_ability(pawn.index, 41).draft, Some(draft.clone()));
            }
            game.pick_ability(pawn.index, id);
        }
        let teams = picks / PAWN_COUNT as u32;
        assert_eq!(players, (1..=teams).collect::<Vec<_>>().repeat(PAWN_COUNT));
        let view = game.view();
        assert_eq!(view.draft, None);
        assert!(view.pawns.iter().all(|p| p.abilities.len() == 1));
    }

    #[test]
    fn there_are_as_many_abilities_as_in_the_rules() {
        let all = game().abilities();
        // The others were deleted.
        assert_eq!(all.len(), 249);
        assert_eq!((all[0].number, &all[0].name[..]), (3, "Side Door"));
        assert!(all
            .iter()
            .all(|a| !a.name.is_empty() && !a.effect.is_empty()));
    }

    #[test]
    fn abilities_have_action_ids_of_their_own() {
        let mut ids = std::collections::HashSet::new();
        let mut check = |action: Action| {
            let id = action_id(action);
            assert_eq!(action_of(id), Some(action));
            assert!(id < FIRST_ANSWER && ids.insert(id), "{action:?}");
        };
        check(Action::Continue);
        check(Action::Roll);
        for pawn in 0..PAWN_COUNT {
            check(Action::Move(pawn));
            check(Action::Bank(pawn));
            for ability in [1, 40, catalog::COUNT as u16] {
                check(Action::Use { pawn, ability });
                for to in [0, 7, 150_000] {
                    check(Action::Step { pawn, ability, to });
                }
            }
        }
    }

    #[test]
    fn a_question_is_answered_with_buttons_pawns_or_squares() {
        let game = drafted(&TRAPPERS);
        let view = game.view();
        assert!(!view.goes_on);
        let foes: Vec<_> = view.pawns.iter().filter(|p| p.selectable).collect();
        assert_eq!(foes.len(), PAWN_COUNT);
        assert_eq!(view.actions.len(), PAWN_COUNT);
        let view = trap(&game);
        assert!(view.tokens.is_empty());
        assert_eq!(view.turn_color, Board::player_color(0));
        let square = view.squares[3].clone();
        let view = game.act(square.id);
        assert!(view.squares.is_empty());
        assert_eq!(view.tokens.len(), 1);
        let token = &view.tokens[0];
        assert_eq!(
            (token.x, token.y),
            (square.x + square.size / 2.0, square.y + square.size / 2.0)
        );
        // An old answer does nothing.
        assert_eq!(game.act(square.id).tokens.len(), 1);
    }

    /// For the first team, a nemesis (214), a pawn that starts on the board with
    /// another one (962), and one that marks a safe square (301).
    const TRAPPERS: [u32; 8] = [214, 41, 962, 42, 301, 44, 46, 48];

    /// Goes on from their draft until there is a square to choose.
    fn trap(game: &Game) -> GameView {
        // The nemesis.
        let foe = game.view().pawns.iter().find(|p| p.selectable).unwrap().id;
        let view = game.click_pawn(foe);
        // The third pawn starts on the board too.
        assert!(view.pawns[2].selectable);
        game.click_pawn(view.pawns[2].id);
        // Enough to pay for it.
        game.state.lock().unwrap().pawns[0][2].points = 14;
        let view = game.view();
        let named = |a: &&ActionView| a.label.starts_with("Trapper");
        let view = game.act(view.actions.iter().find(named).unwrap().id);
        assert!(view.squares.len() > 3);
        view
    }

    /// Plays by hand whatever is asked of the players in `by_hand`, and lets the
    /// game go on by itself otherwise, for some steps.
    fn play_along(game: &Game, by_hand: &[u32], steps: usize) {
        let mut view = game.view();
        for _ in 0..steps {
            let to_act = game.state.lock().unwrap().to_act() as u32 + 1;
            if let Some(draft) = &view.draft {
                assert!(by_hand.contains(&draft.player));
                let mut all = catalog::numbers().map(u32::from);
                let free = all.find(|n| !draft.taken.contains(n)).unwrap();
                let empty = draft.pawns.iter().find(|p| p.ability.is_none());
                view = game.pick_ability(empty.map_or(0, |p| p.index), free);
            } else if view.goes_on {
                if !by_hand.contains(&to_act) {
                    assert!(view.actions.is_empty() && view.target.is_none());
                    assert!(view.pawns.iter().all(|p| !p.selectable && !p.movable));
                }
                view = game.go_on();
            } else if view.message.ends_with("wins!") {
                return;
            } else {
                assert!(by_hand.contains(&to_act), "stuck: {}", view.message);
                let pawn = view.pawns.iter().find(|p| p.selectable && !p.selected);
                view = match (view.actions.first(), view.squares.first(), pawn) {
                    (Some(action), ..) => game.act(action.id),
                    (_, Some(square), _) => game.act(square.id),
                    (.., Some(pawn)) => game.click_pawn(pawn.id),
                    _ => panic!("nothing to do: {}", view.message),
                };
            }
        }
    }

    #[test]
    fn only_the_players_by_hand_are_asked_anything() {
        for (automatic, by_hand) in [
            (vec![1, 3], vec![2]),
            (vec![2], vec![1, 3]),
            (vec![1, 2, 3], vec![]),
            (vec![], vec![1, 2, 3]),
        ] {
            let config = BoardConfig {
                player_count: 3,
                ..BoardConfig::default()
            };
            let game = Game::with_abilities(config, 6, automatic).unwrap();
            play_along(&game, &by_hand, 400);
        }
    }

    /// The same match, saved and resumed.
    fn reopened(game: &Game) -> Arc<Game> {
        Game::resume(game.save().unwrap()).unwrap()
    }

    #[test]
    fn picks_are_taken_back_one_by_one() {
        // With an extra turn and a ban among them.
        let game = Game::with_abilities(two_players(), 6, vec![]).unwrap();
        let mut views = vec![game.view()];
        assert!(!views[0].draft.as_ref().unwrap().can_undo);
        assert_eq!(game.undo_pick(), views[0]);
        for id in [957, 41, 958, 42, 44, 46] {
            let draft = game.view().draft.unwrap();
            let empty = draft.pawns.iter().find(|p| p.ability.is_none());
            views.push(game.pick_ability(empty.map_or(0, |p| p.index), id));
        }
        // Also in a resumed match.
        let game = reopened(&game);
        assert_eq!(Some(game.view()), views.pop());
        while let Some(view) = views.pop() {
            assert_eq!(game.undo_pick(), view);
        }
        assert!(!game.view().draft.unwrap().can_undo);
    }

    #[test]
    fn an_extra_pick_and_leaving_it_are_taken_back() {
        let ids = [973, 41, 42, 44, 46, 48, 50, 53];
        let config = BoardConfig {
            player_count: 2,
            ..BoardConfig::default()
        };
        let game = Game::with_abilities(config, 6, vec![]).unwrap();
        for id in ids {
            let draft = game.view().draft.unwrap();
            let pawn = draft.pawns.iter().find(|p| p.ability.is_none()).unwrap();
            game.pick_ability(pawn.index, id);
        }
        assert!(game.view().draft.unwrap().can_skip);
        let draft = game.undo_pick().draft.unwrap();
        assert_eq!((draft.player, draft.can_skip), (2, false));
        assert!(!draft.taken.contains(&53));
        // The match starts with the last pick, which stays.
        game.pick_ability(3, 53);
        let started = game.skip_pick();
        assert_eq!(started.draft, None);
        assert_eq!(game.undo_pick(), started);
    }

    #[test]
    fn taking_a_pick_back_skips_the_automatic_players() {
        let config = BoardConfig {
            player_count: 3,
            ..BoardConfig::default()
        };
        let game = Game::with_abilities(config, 6, vec![1, 3]).unwrap();
        let before = game.view();
        // Player 1 has picked, but there is no pick of a person to take back.
        assert!(!before.draft.as_ref().unwrap().can_undo);
        let after = game.pick_ability(0, 41).draft;
        // The automatic ones could have picked it, and then nothing happens.
        if after != before.draft {
            assert!(after.unwrap().can_undo);
        }
        assert_eq!(game.undo_pick(), before);
    }

    #[test]
    fn a_resumed_match_looks_the_same() {
        // In the draft, with a question for the first team, then with squares
        // to choose, and at last in the first turn.
        let drafting = drafted(&TRAPPERS[..3]);
        assert!(drafting.view().draft.is_some());
        assert_eq!(reopened(&drafting).view(), drafting.view());

        let game = reopened(&drafted(&TRAPPERS));
        assert_eq!(reopened(&game).view(), game.view());
        let view = trap(&game);
        let game = reopened(&game);
        assert_eq!(game.view(), view);
        let view = game.act(view.squares[3].id);
        assert_eq!(view.tokens.len(), 1);
        assert_eq!(reopened(&game).view(), view);
    }

    #[test]
    fn a_resumed_match_keeps_its_settings_and_the_roll() {
        let config = BoardConfig {
            pawn_count: 3,
            start_offset: Some(4),
            ..two_players()
        };
        let game = Game::with_abilities(config.clone(), 9, vec![2]).unwrap();
        let resumed = reopened(&game);
        assert_eq!((resumed.config(), resumed.dice_sides), (config, 9));
        assert!(resumed.state.lock().unwrap().is_automatic(1));

        let game = self::game();
        set(&game, [[Some(0), Some(2), None, None], HOME]);
        game.play(3);
        let selected = game.click_pawn(0);
        let resumed = reopened(&game);
        assert_eq!(resumed.view(), selected);
        assert_eq!(cells(&resumed.click_pawn(0))[0], (0, (2, 1)));
    }

    #[test]
    fn a_match_that_is_over_is_not_saved() {
        let game = game();
        assert!(game.save().is_some());
        game.state.lock().unwrap().stage = Stage::Over;
        assert_eq!(game.save(), None);
    }

    #[test]
    fn what_is_not_a_saved_match_is_refused() {
        let saved = game().save().unwrap();
        let error = |text: &str| Game::resume(text.into()).unwrap_err().to_string();
        for text in ["", "{}", &saved[..saved.len() / 2]] {
            assert_eq!(error(text), "The saved match is damaged.");
        }
        let version = |n: u32| format!("\"version\":{n}");
        let old = saved.replacen(&version(SAVE_VERSION), &version(SAVE_VERSION - 1), 1);
        assert!(error(&old).contains("another version"));
        // Even if nothing else in it can be read.
        let new = format!("{{{}}}", version(SAVE_VERSION + 1));
        assert!(error(&new).contains("another version"));
    }

    #[test]
    fn the_info_has_the_variables_and_what_the_key_costs_each_team() {
        let g = game();
        let info = g.info();
        let value = |name: &str| {
            let found = info.variables.iter().find(|v| v.name == name);
            &found.unwrap_or_else(|| panic!("no {name}")).value[..]
        };
        assert_eq!(info.key_price, 15);
        assert_eq!(value("Players"), "2");
        assert_eq!(value("Dice sides"), "6");
        assert_eq!(value("Start offset"), "16 (entry)");
        assert_eq!(value("Safe gaps"), "7, 5, 5");
        assert_eq!(value("Steps from start to goal"), "44");
        let prices = |g: &Game| g.info().teams.into_iter().map(|t| t.price);
        assert_eq!(prices(&g).collect::<Vec<_>>(), ["15", "15"]);

        // An ability that makes the key cheaper only for its pawn.
        let personal = catalog::numbers().find(|&n| catalog::get(n).name == "Personal Key");
        let g = Game::with_abilities(two_players(), 6, vec![]).unwrap();
        g.pick_ability(1, personal.unwrap().into());
        assert_eq!(prices(&g).collect::<Vec<_>>(), ["15", "15"]);
        // It works once the pawn is on the track.
        g.state.lock().unwrap().pawns[0][1].progress = Some(0);
        assert_eq!(
            prices(&g).collect::<Vec<_>>(),
            ["pawn 1: 15, pawn 2: 12, pawn 3: 15, pawn 4: 15", "15"]
        );
    }

    #[test]
    fn nobody_can_play_for_an_automatic_player() {
        let g = game();
        set(&g, [[Some(0), Some(2), None, None], HOME]);
        g.state.lock().unwrap().automatic = [0].into();
        let v = g.play(3);
        assert!(v.goes_on && v.actions.is_empty());
        assert_eq!(g.click_pawn(0), v);
        assert_eq!(g.act(action_id(Action::Move(0))), v);
        assert_eq!(turn(&g), 0);
        g.go_on();
        assert_eq!(turn(&g), 1);
    }

    #[test]
    fn the_color_changes_with_the_roll() {
        let g = game();
        let shown = |v: &GameView| (v.turn_color.clone(), v.roll);
        let moving = |v: &GameView| (v.moving_color.clone(), v.moving_roll);
        let of = |player, roll| (Board::player_color(player).to_string(), roll);
        assert_eq!(shown(&g.view()), of(0, None));
        // Nothing to do with it: the turn passes, but the dice does not roll yet.
        let v = g.play(3);
        assert_eq!((turn(&g), v.goes_on), (1, true));
        assert_eq!((shown(&v), moving(&v)), (of(0, Some(3)), of(0, Some(3))));
        // The same number again.
        assert_eq!(shown(&g.play(3)), of(1, Some(3)));
        // A pawn that comes out moves with the color of who rolled.
        let v = g.play(5);
        assert_eq!((turn(&g), v.moves.len()), (1, 1));
        assert_eq!((shown(&v), moving(&v)), (of(0, Some(5)), of(0, Some(5))));
        assert_eq!(shown(&reopened(&g).view()), of(0, Some(5)));
    }

    #[test]
    fn a_player_with_something_to_do_before_the_roll_has_no_roll_yet() {
        let g = game();
        g.play(3);
        let mut state = g.state.lock().unwrap();
        // The dice waits for the second player.
        assert_eq!(state.shown_resting(false), (1, None));
        // The turn has just passed, so what moves is still of the first.
        assert_eq!(state.shown_moving(), (0, Some(3)));
        state.roll(4, &mut || 1);
        assert_eq!(state.shown_moving(), (1, Some(4)));
    }
}
