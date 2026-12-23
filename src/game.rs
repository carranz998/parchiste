//! A local game on one machine: the players take turns, and the dice brings
//! their pawns out and moves them.
//!
//! A turn is one roll, by the players in the order of their rows. Rolling a [`SPAWN_ROLL`] puts a new pawn on the start square while any are
//! left at home. Every other roll, and a [`SPAWN_ROLL`] with nobody left at
//! home, moves one of the player's pawns on the board, picked by the player, or
//! at once if only one can move. The
//! first player with every pawn at the goal wins, and the game ends.
//!
//! The board drawing never changes, so the apps draw it once and keep it. What
//! does change, the pawns, is handed over as a small [`GameView`] after every
//! action, for the apps to draw on top. When the action moved a pawn, the view
//! also lists the squares it walked, for the apps to animate.

use std::sync::{Arc, Mutex};

use crate::board::{Board, CELL_SIZE, HOME_LENGTH, MARGIN};
use crate::config::BoardConfig;
use crate::dice::roll_dice;
use crate::error::describe_build_errors;
use crate::ffi::ParchisteError;

/// The roll that brings a pawn out.
const SPAWN_ROLL: u32 = 5;
/// Pawns of a player.
const PAWN_COUNT: usize = 4;
// Every pawn has its own place at home.
const _: () = assert!(PAWN_COUNT == HOME_LENGTH);
/// Time a pawn takes to hop to the next square, in milliseconds.
const HOP_MS: usize = 180;
/// Time a pawn takes to go from home to its start square, in milliseconds.
const SPAWN_MS: usize = 500;
/// Time between a turn starting and its roll, in milliseconds: enough to read
/// what happened in the last one.
const ROLL_DELAY_MS: u32 = 1000;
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
    /// true while the last roll can move this pawn.
    pub movable: bool,
    /// true while a click on this pawn does something.
    pub selectable: bool,
    /// true for the pawn clicked last, until it moves or the turn ends.
    pub selected: bool,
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

/// How a pawn got to where it is now, to animate it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PawnMove {
    /// The [`PawnView::id`] of the pawn.
    pub id: u32,
    /// The points it hops through, from where it was to where it is now: at
    /// least two.
    pub path: Vec<PathPoint>,
    /// How long the whole animation lasts; every hop takes the same time.
    pub duration_ms: u32,
}

/// Everything about a game that changes, ready to show.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct GameView {
    /// Every pawn, by [`PawnView::id`].
    pub pawns: Vec<PawnView>,
    /// The pawn moved by the action that returned this view, if any.
    pub moved: Option<PawnMove>,
    /// Where the last roll takes the selected pawn, while it waits to move.
    pub target: Option<TargetView>,
    /// The colour of the player whose turn it is, or of the winner once the
    /// game is over, as #rrggbb.
    pub turn_color: String,
    /// The last roll, whoever rolled it, or `None` before the first.
    pub roll: Option<u32>,
    /// true when the apps have to call [`Game::roll`], [`roll_delay_ms`] after
    /// showing this view and any move in it. false while a pawn has to be
    /// picked, once the game is over, and if no roll can ever bring a pawn out.
    pub can_roll: bool,
    /// What happened or what to do next, in one line.
    pub message: String,
}

#[derive(Debug)]
struct State {
    /// By player, the steps each pawn has taken from its start square; `None`
    /// at home.
    pawns: Vec<[Option<usize>; PAWN_COUNT]>,
    /// The player whose turn it is, or the winner once the game is over.
    turn: usize,
    roll: Option<u32>,
    /// true from a roll that can move a pawn until one is picked.
    picking: bool,
    /// The pawn clicked last, of the player whose turn it is.
    selected: Option<usize>,
    /// true once the selected pawn has been clicked after the roll, so the next
    /// click on it moves it.
    confirming: bool,
    message: String,
}

impl State {
    /// Passes the turn to the next player, saying what happened in this one.
    fn end_turn(&mut self, happened: &str) {
        let player = self.turn + 1;
        self.turn = player % self.pawns.len();
        self.picking = false;
        self.selected = None;
        self.confirming = false;
        self.message = format!(
            "Player {player} {happened}. Player {}'s turn",
            self.turn + 1
        );
    }

    /// Says how to pick a pawn, while one has to be picked.
    fn ask_for_pawn(&mut self) {
        if let (true, Some(roll)) = (self.picking, self.roll) {
            let player = self.turn + 1;
            self.message = if self.confirming {
                format!("Player {player}, pick it again to move {roll}, or pick another pawn")
            } else if self.selected.is_some() {
                format!("Player {player}, pick it twice to move {roll}, or pick another pawn")
            } else {
                format!("Player {player}, pick a pawn to see where {roll} takes it")
            };
        }
    }
}

/// How long the apps wait before rolling the dice for the next player.
#[uniffi::export]
pub fn roll_delay_ms() -> u32 {
    ROLL_DELAY_MS
}

/// A game in progress. Every action returns the new [`GameView`].
#[derive(Debug, uniffi::Object)]
pub struct Game {
    board: Board,
    dice_sides: u32,
    state: Mutex<State>,
}

#[uniffi::export]
impl Game {
    /// Starts a game with every pawn at home, on the board `config` describes.
    #[uniffi::constructor]
    pub fn new(config: BoardConfig, dice_sides: u32) -> Result<Arc<Self>, ParchisteError> {
        let board = Board::build(&config)
            .map_err(|errors| ParchisteError::Build(describe_build_errors(&errors)))?;
        let message = if dice_sides < SPAWN_ROLL {
            format!("This dice never rolls a {SPAWN_ROLL}, so no pawn can come out")
        } else {
            format!("Player 1 starts. A {SPAWN_ROLL} brings a pawn out")
        };
        let state = Mutex::new(State {
            pawns: vec![[None; PAWN_COUNT]; board.player_count()],
            turn: 0,
            roll: None,
            picking: false,
            selected: None,
            confirming: false,
            message,
        });
        Ok(Arc::new(Self {
            board,
            dice_sides,
            state,
        }))
    }

    pub fn view(&self) -> GameView {
        self.view_of(&self.state.lock().unwrap())
    }

    /// Rolls the dice for the player whose turn it is. If only one pawn can
    /// move, it moves at once. Does nothing while a pawn has to be picked.
    pub fn roll(&self) -> GameView {
        self.play(roll_dice(self.dice_sides))
    }

    /// Picks a pawn of the player whose turn it is. The first click selects it,
    /// which shows where the last roll takes it; a second click on the same pawn
    /// moves it and ends the turn. It can also be selected before the roll, but
    /// only clicks after the roll count towards moving it.
    /// Does nothing if the pawn cannot be picked.
    pub fn click_pawn(&self, id: u32) -> GameView {
        let mut state = self.state.lock().unwrap();
        let (player, pawn) = (id as usize / PAWN_COUNT, id as usize % PAWN_COUNT);
        if state.confirming && player == state.turn && state.selected == Some(pawn) {
            drop(state);
            return self.move_pawn(id);
        }
        if self.is_selectable(&state, player, pawn) {
            state.selected = Some(pawn);
            state.confirming = state.picking;
            state.ask_for_pawn();
        }
        self.view_of(&state)
    }
}

impl Game {
    /// Moves a pawn by the last roll and ends the turn. Does nothing if the
    /// pawn cannot move or is not the player's.
    fn move_pawn(&self, id: u32) -> GameView {
        let mut state = self.state.lock().unwrap();
        let (player, pawn) = (id as usize / PAWN_COUNT, id as usize % PAWN_COUNT);
        let from = state.pawns.get(player).and_then(|pawns| pawns[pawn]);
        if let (Some(from), Some(progress)) = (from, self.destination(&state, player, pawn)) {
            let before = self.view_of(&state);
            state.pawns[player][pawn] = Some(progress);
            if self.is_over(&state) {
                state.picking = false;
                state.selected = None;
                state.confirming = false;
                state.message = format!("Player {} wins!", player + 1);
            } else if progress == self.board.trip_length() {
                state.end_turn("got a pawn to the goal");
            } else {
                let roll = state.roll.unwrap_or_default();
                state.end_turn(&format!("moved {roll}"));
            }
            let between = self.squares_between(player, from, progress);
            return self.view_after_move(&state, &before, id, between, HOP_MS);
        }
        self.view_of(&state)
    }

    /// Applies a dice result.
    fn play(&self, roll: u32) -> GameView {
        let mut state = self.state.lock().unwrap();
        if state.picking || self.is_over(&state) {
            return self.view_of(&state);
        }
        state.roll = Some(roll);
        let turn = state.turn;
        let at_home = state.pawns[turn].iter().position(Option::is_none);
        if let (SPAWN_ROLL, Some(pawn)) = (roll, at_home) {
            let before = self.view_of(&state);
            state.pawns[turn][pawn] = Some(0);
            state.end_turn("brought a pawn out");
            let id = (turn * PAWN_COUNT + pawn) as u32;
            return self.view_after_move(&state, &before, id, Vec::new(), SPAWN_MS);
        }
        state.picking = true;
        let movable: Vec<usize> = (0..PAWN_COUNT)
            .filter(|&pawn| self.destination(&state, turn, pawn).is_some())
            .collect();
        match movable[..] {
            [] => state.end_turn(&format!("rolled {roll} and can't move")),
            // Nothing to choose: it moves without being picked.
            [pawn] => {
                drop(state);
                return self.move_pawn((turn * PAWN_COUNT + pawn) as u32);
            }
            _ => {
                // A pawn selected before the roll stays so, if it can move.
                state.selected = state.selected.filter(|pawn| movable.contains(pawn));
                state.ask_for_pawn();
            }
        }
        self.view_of(&state)
    }

    /// Where the pending roll takes a pawn, in steps from its start, or `None`
    /// if it cannot move: it must belong to the player whose turn it is, and
    /// the goal must be reached exactly.
    fn destination(&self, state: &State, player: usize, pawn: usize) -> Option<usize> {
        if !state.picking || player != state.turn {
            return None;
        }
        let progress = state.pawns[player][pawn]?.checked_add(state.roll? as usize)?;
        (progress <= self.board.trip_length()).then_some(progress)
    }

    /// true if a click on a pawn does something: once the dice is rolled, for
    /// the pawns it can move; before, for the player's pawns on their way.
    fn is_selectable(&self, state: &State, player: usize, pawn: usize) -> bool {
        if state.picking {
            return self.destination(state, player, pawn).is_some();
        }
        player == state.turn
            && state.pawns[player][pawn].is_some_and(|p| p < self.board.trip_length())
    }

    /// Where the last roll takes the selected pawn.
    fn target(&self, state: &State) -> Option<TargetView> {
        let progress = self.destination(state, state.turn, state.selected?)?;
        let (column, row) = self.board.cell_at(state.turn, progress)?;
        let corner = point_at(column as f32, row as f32);
        Some(TargetView {
            x: corner.x,
            y: corner.y,
            size: CELL_SIZE as f32,
            color: Board::player_color(state.turn).into(),
        })
    }

    /// The centres of the squares a pawn hops through between two others.
    fn squares_between(&self, player: usize, from: usize, to: usize) -> Vec<PathPoint> {
        let steps = to - from;
        let hops = steps.min(MAX_HOPS);
        (1..hops)
            .filter_map(|hop| self.board.cell_at(player, from + steps * hop / hops))
            .map(|(column, row)| point_at(column as f32 + 0.5, row as f32 + 0.5))
            .collect()
    }

    /// The view once pawn `id` has moved, with its path from where it was drawn
    /// `before`, through the points in `between`, to where it is drawn now.
    fn view_after_move(
        &self,
        state: &State,
        before: &GameView,
        id: u32,
        between: Vec<PathPoint>,
        hop_ms: usize,
    ) -> GameView {
        let mut view = self.view_of(state);
        let mut path = vec![point_of(before, id)];
        path.extend(between);
        path.push(point_of(&view, id));
        view.moved = Some(PawnMove {
            id,
            duration_ms: ((path.len() - 1) * hop_ms) as u32,
            path,
        });
        view
    }

    /// true once the player whose turn it is has won. The turn stays with them.
    fn is_over(&self, state: &State) -> bool {
        let goal = Some(self.board.trip_length());
        state.pawns[state.turn].iter().all(|&p| p == goal)
    }

    fn view_of(&self, state: &State) -> GameView {
        // Every pawn: its owner, its number and its square, if not at home.
        let mut placed = Vec::new();
        for (player, pawns) in state.pawns.iter().enumerate() {
            for (pawn, progress) in pawns.iter().enumerate() {
                let cell = progress.and_then(|p| self.board.cell_at(player, p));
                placed.push((player, pawn, cell));
            }
        }
        let pawns = placed
            .iter()
            .enumerate()
            .map(|(i, &(player, pawn, cell))| {
                let (point, radius) = if let Some((column, row)) = cell {
                    let sharing = placed.iter().filter(|p| p.2 == cell).count();
                    let slot = placed[..i].iter().filter(|p| p.2 == cell).count();
                    let (dx, dy, radius) = place_in_cell(slot, sharing);
                    (point_at(column as f32 + dx, row as f32 + dy), radius)
                } else {
                    // Home is left of the track, with a place for each pawn.
                    let (dx, dy, radius) = place_in_cell(0, 1);
                    let column = pawn as f32 - HOME_LENGTH as f32;
                    (point_at(column + dx, player as f32 + dy), radius)
                };
                let color = Board::player_color(player);
                PawnView {
                    id: i as u32,
                    x: point.x,
                    y: point.y,
                    radius: radius * CELL_SIZE as f32,
                    color: color.into(),
                    number: (Board::same_color_before(player) * PAWN_COUNT + pawn + 1) as u32,
                    number_color: readable_on(color).into(),
                    movable: self.destination(state, player, pawn).is_some(),
                    selectable: self.is_selectable(state, player, pawn),
                    selected: player == state.turn && state.selected == Some(pawn),
                }
            })
            .collect();
        GameView {
            pawns,
            moved: None,
            target: self.target(state),
            turn_color: Board::player_color(state.turn).into(),
            roll: state.roll,
            can_roll: self.dice_sides >= SPAWN_ROLL && !state.picking && !self.is_over(state),
            message: state.message.clone(),
        }
    }
}

/// Where a view shows a pawn.
fn point_of(view: &GameView, id: u32) -> PathPoint {
    let pawn = &view.pawns[id as usize];
    PathPoint {
        x: pawn.x,
        y: pawn.y,
    }
}

/// The point of the drawing at a column and row, in squares from the top-left
/// corner of the track. The columns of the homes are negative.
fn point_at(column: f32, row: f32) -> PathPoint {
    let (side, margin) = (CELL_SIZE as f32, MARGIN as f32);
    PathPoint {
        x: margin + (HOME_LENGTH as f32 + column) * side,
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

    const HOME: [Option<usize>; PAWN_COUNT] = [None; PAWN_COUNT];

    /// Two players on the default rows: L = 17, G = 10, start on the entry, so
    /// a trip is one lap of 34 squares and 10 steps to the goal.
    fn game() -> Arc<Game> {
        let config = BoardConfig {
            player_count: 2,
            ..BoardConfig::default()
        };
        Game::new(config, 6).unwrap()
    }

    /// The square a point is in, which must not be in a home.
    fn cell(x: f32, y: f32) -> (usize, usize) {
        let index = |v: f32| ((v - MARGIN as f32) / CELL_SIZE as f32) as usize;
        (index(x) - HOME_LENGTH, index(y))
    }

    /// true for a pawn drawn left of the track.
    fn at_home(p: &PawnView) -> bool {
        p.x < (MARGIN + HOME_LENGTH * CELL_SIZE) as f32
    }

    /// Each pawn's id and square, without those at home.
    fn cells(view: &GameView) -> Vec<(u32, (usize, usize))> {
        let pawns = view.pawns.iter().filter(|p| !at_home(p));
        pawns.map(|p| (p.id, cell(p.x, p.y))).collect()
    }

    /// The squares the last action's pawn went through.
    fn walked(view: &GameView) -> Vec<(usize, usize)> {
        let path = &view.moved.as_ref().unwrap().path;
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
        state.pawns = pawns.to_vec();
        state.turn = 0;
        state.picking = false;
        state.selected = None;
        state.confirming = false;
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
        assert!(v.moved.is_none() && !v.can_roll);
        // Clicks on pawns that cannot be picked change nothing.
        for id in [2, 4, 8, u32::MAX] {
            assert_eq!(g.click_pawn(id), v);
        }
        let v = g.click_pawn(0);
        assert_eq!(cells(&v)[0], (0, (2, 1)));
        assert_eq!(v.moved.as_ref().unwrap().id, 0);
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
        assert!(v.can_roll && v.moved.is_none());
        assert_eq!(preview(&g.play(3)), (vec![0], Some((2, 1))));
        // Clicks from before the roll do not count: it still takes two.
        let v = g.click_pawn(0);
        assert_eq!(preview(&v), (vec![0], Some((2, 1))));
        assert!(v.moved.is_none() && !v.can_roll);
        assert!(g.click_pawn(0).moved.is_some());

        // The roll takes this one past the goal: it is no longer selected.
        set(&g, [[Some(0), Some(43), Some(0), None], HOME]);
        g.click_pawn(1);
        let v = g.play(3);
        assert_eq!(preview(&v), (vec![], None));
        assert_eq!(selectable(&v), [0, 2]);
    }

    #[test]
    fn the_only_pawn_that_can_move_moves_without_a_click() {
        let g = game();
        // The others are at home, at the goal or too close to it.
        set(&g, [[Some(43), Some(0), Some(44), None], HOME]);
        // Even if another one was selected before the roll.
        g.click_pawn(0);
        let v = g.play(3);
        assert_eq!(walked(&v), [(16, 0), (0, 1), (1, 1), (2, 1)]);
        assert_eq!(v.moved.as_ref().unwrap().id, 1);
        assert_eq!(preview(&v), (vec![], None));
        assert!(v.can_roll && movable(&v).is_empty());
        assert_eq!(v.message, "Player 1 moved 3. Player 2's turn");
        assert_eq!(turn(&g), 1);
    }

    #[test]
    fn every_player_takes_a_turn_in_row_order() {
        let g = Game::new(BoardConfig::default(), 6).unwrap();
        for player in 0..12 {
            assert_eq!(turn(&g), player % 6);
            assert_eq!(g.view().turn_color, Board::player_color(player % 6));
            g.play(5);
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
        let can_roll = |sides| {
            let game = Game::new(BoardConfig::default(), sides).unwrap();
            game.view().can_roll
        };
        assert!(!can_roll(SPAWN_ROLL - 1));
        assert!(can_roll(SPAWN_ROLL));
    }

    #[test]
    fn only_a_five_brings_a_pawn_out() {
        let g = game();
        for (i, roll) in [1, 2, 3, 4, 6, 6].into_iter().enumerate() {
            assert_eq!(turn(&g), i % 2);
            let v = g.play(roll);
            assert!(cells(&v).is_empty() && v.can_roll, "rolled {roll}");
        }
        assert_eq!(cells(&g.play(5)), [(0, (16, 0))]);
    }

    #[test]
    fn a_roll_moves_one_of_the_players_own_pawns() {
        let g = game();
        set(
            &g,
            [[Some(0), Some(0), None, None], [Some(0), None, None, None]],
        );
        let v = g.play(3);
        assert_eq!(movable(&v), [0, 1]);
        assert!(!v.can_roll);
        // The dice waits for the pick, and the other player's pawn, one at
        // home and one that does not exist cannot be picked.
        assert_eq!(g.play(6), v);
        for id in [4, 2, 8, u32::MAX] {
            assert_eq!(g.move_pawn(id), v);
        }
        let v = g.move_pawn(1);
        assert_eq!(cells(&v), [(0, (16, 0)), (1, (2, 1)), (4, (16, 1))]);
        assert!(v.can_roll);
        assert_eq!(turn(&g), 1);
        // One roll moves one pawn.
        assert_eq!(g.move_pawn(0), GameView { moved: None, ..v });
        assert_eq!(g.play(2).moved.unwrap().id, 4);
    }

    #[test]
    fn a_five_moves_once_every_pawn_is_out() {
        let g = game();
        set(&g, [[Some(0); PAWN_COUNT], HOME]);
        let v = g.play(5);
        assert_eq!(movable(&v), [0, 1, 2, 3]);
        assert_eq!(cells(&g.move_pawn(2))[2], (2, (4, 1)));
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
        assert_eq!(g.board.trip_length(), 102 + 12 + 10);
        assert_eq!(g.board.cell_at(0, 13), Some((0, 1)));
        assert_eq!(g.board.cell_at(0, 115), Some((17, 0)));
    }

    #[test]
    fn the_goal_needs_the_exact_roll() {
        let g = game();
        let pawns = [Some(42), Some(0), None, None];
        set(&g, [pawns, HOME]);
        assert_eq!(g.play(3).moved.unwrap().id, 1);
        set(&g, [pawns, HOME]);
        g.play(2);
        assert_eq!(cells(&g.move_pawn(0))[0], (0, (26, 0)));

        // Nothing to pick: the roll is lost and the turn passes.
        set(&g, [[Some(44), Some(43), None, None], HOME]);
        assert!(g.play(4).can_roll);
        assert_eq!(turn(&g), 1);
    }

    #[test]
    fn the_first_player_with_every_pawn_at_the_goal_wins() {
        let g = game();
        set(&g, [HOME, [Some(44), Some(44), Some(44), Some(43)]]);
        g.play(1);
        let v = g.play(1);
        assert_eq!(v.message, "Player 2 wins!");
        assert_eq!(v.turn_color, Board::player_color(1));
        assert!(!v.can_roll && movable(&v).is_empty());
        assert_eq!(g.play(5), GameView { moved: None, ..v });
    }

    #[test]
    fn a_moved_pawn_walks_square_by_square() {
        let g = game();
        // Around the end of a row, from a shared square to a shared square.
        let mut pawns = [Some(0), Some(0), Some(3), None];
        set(&g, [pawns, HOME]);
        let before = g.play(3);
        assert_eq!(before.moved, None);
        let v = g.move_pawn(1);
        let moved = v.moved.clone().unwrap();
        assert_eq!((moved.id, moved.duration_ms), (1, 3 * HOP_MS as u32));
        assert_eq!(walked(&v), [(16, 0), (0, 1), (1, 1), (2, 1)]);
        // It starts and ends exactly where the pawn is drawn.
        assert_eq!(moved.path[0], point_of(&before, 1));
        assert_eq!(moved.path[3], point_of(&v, 1));
        assert_eq!(g.view().moved, None);

        // Off the track, into the hallway.
        pawns = [Some(33), None, None, None];
        set(&g, [pawns, HOME]);
        assert_eq!(walked(&g.play(3)), [(15, 0), (16, 0), (17, 0), (18, 0)]);
    }

    #[test]
    fn a_pawn_coming_out_goes_from_home_to_its_start() {
        let g = game();
        let before = g.view();
        let v = g.play(5);
        let moved = v.moved.clone().unwrap();
        assert_eq!((moved.id, moved.duration_ms), (0, SPAWN_MS as u32));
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
    fn color_and_number_tell_every_pawn_apart() {
        let numbers = |view: &GameView| -> Vec<u32> {
            let pawns = view.pawns.iter();
            pawns.map(|p| p.number).collect()
        };
        assert_eq!(numbers(&game().view()), [1, 2, 3, 4, 1, 2, 3, 4]);

        // More players than colours.
        let g = game();
        g.state.lock().unwrap().pawns = vec![HOME; 40];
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
        g.state.lock().unwrap().pawns[0] = [Some(0); PAWN_COUNT];
        g.play(100);
        let v = g.move_pawn(0);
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
        assert!(g.play(u32::MAX).can_roll);
    }
}
