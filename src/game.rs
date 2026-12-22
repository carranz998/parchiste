//! A local game on one machine: the players take turns, and the dice brings
//! their pawns out and moves them.
//!
//! A turn is one roll, by the players in the order of their rows. Rolling a [`SPAWN_ROLL`] puts a new pawn on the start square while any are
//! left at home. Every other roll, and a [`SPAWN_ROLL`] with nobody left at
//! home, moves one of the player's pawns on the board, picked by the player. The
//! first player with every pawn at the goal wins, and the game ends.
//!
//! The board drawing never changes, so the apps draw it once and keep it. What
//! does change, the pawns, is handed over as a small [`GameView`] after every
//! action, for the apps to draw on top.

use std::sync::{Arc, Mutex};

use crate::board::{Board, CELL_SIZE, MARGIN};
use crate::config::BoardConfig;
use crate::dice::roll_dice;
use crate::error::describe_build_errors;
use crate::ffi::ParchisteError;

/// The roll that brings a pawn out.
const SPAWN_ROLL: u32 = 5;
/// Pawns of a player.
const PAWN_COUNT: usize = 4;

/// A pawn on the board, in the units of [`BoardSvg`](crate::BoardSvg)'s size
/// and measured from the drawing's top-left corner.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PawnView {
    /// What [`Game::move_pawn`] takes.
    pub id: u32,
    /// Centre of the pawn.
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// Its owner's colour, as #rrggbb.
    pub color: String,
    /// true while the last roll can move this pawn.
    pub movable: bool,
}

/// Everything about a game that changes, ready to show.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct GameView {
    pub pawns: Vec<PawnView>,
    /// The colour of the player whose turn it is, or of the winner once the
    /// game is over, as #rrggbb.
    pub turn_color: String,
    /// The last roll, whoever rolled it, or `None` before the first.
    pub roll: Option<u32>,
    /// false while a pawn has to be picked, and once the game is over.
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
    message: String,
}

impl State {
    /// Passes the turn to the next player, saying what happened in this one.
    fn end_turn(&mut self, happened: &str) {
        let player = self.turn + 1;
        self.turn = player % self.pawns.len();
        self.picking = false;
        self.message = format!("Player {player} {happened}. Player {}, roll", self.turn + 1);
    }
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
            format!("Player 1, roll. A {SPAWN_ROLL} brings a pawn out")
        };
        let state = Mutex::new(State {
            pawns: vec![[None; PAWN_COUNT]; board.player_count()],
            turn: 0,
            roll: None,
            picking: false,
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

    /// Rolls the dice for the player whose turn it is. Does nothing while a
    /// pawn has to be picked.
    pub fn roll(&self) -> GameView {
        self.play(roll_dice(self.dice_sides))
    }

    /// Moves a pawn by the last roll and ends the turn. Does nothing if the
    /// pawn cannot move or is not the player's.
    pub fn move_pawn(&self, id: u32) -> GameView {
        let mut state = self.state.lock().unwrap();
        let (player, pawn) = (id as usize / PAWN_COUNT, id as usize % PAWN_COUNT);
        if let Some(progress) = self.destination(&state, player, pawn) {
            state.pawns[player][pawn] = Some(progress);
            if self.is_over(&state) {
                state.picking = false;
                state.message = format!("Player {} wins!", player + 1);
            } else if progress == self.board.trip_length() {
                state.end_turn("got a pawn to the goal");
            } else {
                let roll = state.roll.unwrap_or_default();
                state.end_turn(&format!("moved {roll}"));
            }
        }
        self.view_of(&state)
    }
}

impl Game {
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
            state.pawns[turn][pawn] = Some(0);
            state.end_turn("brought a pawn out");
            return self.view_of(&state);
        }
        state.picking = true;
        if (0..PAWN_COUNT).any(|pawn| self.destination(&state, turn, pawn).is_some()) {
            state.message = format!("Player {}, pick a pawn to move {roll}", turn + 1);
        } else {
            state.end_turn(&format!("rolled {roll} and can't move"));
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

    /// true once the player whose turn it is has won. The turn stays with them.
    fn is_over(&self, state: &State) -> bool {
        let goal = Some(self.board.trip_length());
        state.pawns[state.turn].iter().all(|&p| p == goal)
    }

    fn view_of(&self, state: &State) -> GameView {
        // Every pawn on the board: its owner, its number and its square.
        let mut placed = Vec::new();
        for (player, pawns) in state.pawns.iter().enumerate() {
            for (pawn, progress) in pawns.iter().enumerate() {
                if let Some(cell) = progress.and_then(|p| self.board.cell_at(player, p)) {
                    placed.push((player, pawn, cell));
                }
            }
        }
        let pawns = placed
            .iter()
            .enumerate()
            .map(|(i, &(player, pawn, cell))| {
                let sharing = placed.iter().filter(|p| p.2 == cell).count();
                let slot = placed[..i].iter().filter(|p| p.2 == cell).count();
                let (dx, dy, radius) = place_in_cell(slot, sharing);
                let (side, margin) = (CELL_SIZE as f32, MARGIN as f32);
                PawnView {
                    id: (player * PAWN_COUNT + pawn) as u32,
                    x: margin + (cell.0 as f32 + dx) * side,
                    y: margin + (cell.1 as f32 + dy) * side,
                    radius: radius * side,
                    color: Board::player_color(player).into(),
                    movable: self.destination(state, player, pawn).is_some(),
                }
            })
            .collect();
        GameView {
            pawns,
            turn_color: Board::player_color(state.turn).into(),
            roll: state.roll,
            can_roll: !state.picking && !self.is_over(state),
            message: state.message.clone(),
        }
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

    /// Each pawn's id and square.
    fn cells(view: &GameView) -> Vec<(u32, (usize, usize))> {
        let cell = |v: f32| ((v - MARGIN as f32) / CELL_SIZE as f32) as usize;
        view.pawns
            .iter()
            .map(|p| (p.id, (cell(p.x), cell(p.y))))
            .collect()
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
        assert_eq!(v.pawns.len(), 12);
        for p in &v.pawns {
            let player = p.id as usize / PAWN_COUNT;
            assert_eq!(p.color, Board::player_color(player));
        }
        assert_eq!(cells(&v)[2], (4, (16, 1)));
    }

    #[test]
    fn only_a_five_brings_a_pawn_out() {
        let g = game();
        for (i, roll) in [1, 2, 3, 4, 6, 6].into_iter().enumerate() {
            assert_eq!(turn(&g), i % 2);
            let v = g.play(roll);
            assert!(v.pawns.is_empty() && v.can_roll, "rolled {roll}");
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
        assert_eq!(g.move_pawn(0), v);
        assert_eq!(movable(&g.play(2)), [4]);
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
        assert_eq!(movable(&g.play(3)), [1]);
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
        g.play(1);
        let v = g.move_pawn(7);
        assert_eq!(v.message, "Player 2 wins!");
        assert_eq!(v.turn_color, Board::player_color(1));
        assert!(!v.can_roll && movable(&v).is_empty());
        assert_eq!(g.play(5), v);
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
        assert_ne!(v.pawns[0].x, v.pawns[1].x);
    }

    #[test]
    fn a_huge_roll_does_not_overflow() {
        let g = Game::new(BoardConfig::default(), u32::MAX).unwrap();
        g.play(5);
        assert!(g.play(u32::MAX).can_roll);
    }
}
