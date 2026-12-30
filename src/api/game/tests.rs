use super::*;
use crate::config::MAX_PAWN_COUNT;
use crate::rules::test_support::PAWN_COUNT;
use crate::rules::{catalog, Action, Pawn, Stage, SPAWN_ROLL};
use crate::save::SAVE_VERSION;
use crate::view::action_ids::action_id;
use crate::view::moves::{FLIGHT_MS, MAX_HOPS};
use crate::view::svg::{CELL_SIZE, MARGIN};
use crate::view::{ActionView, PathPoint, PawnView, DUEL_DELAY_MS};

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
    game.act(
        action
            .unwrap_or_else(|| panic!("{:?}", labels(&view)))
            .id
            .clone(),
    )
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
fn a_long_move_has_a_short_path() {
    let g = Game::new(BoardConfig::default(), 100).unwrap();
    g.state.lock().unwrap().pawns[0][0].progress = Some(0);
    g.play(100);
    let v = g.act(action_id(Action::Move(0)));
    assert_eq!(walked(&v).len(), MAX_HOPS + 1);
    assert_eq!(walked(&v).last(), Some(&cells(&v)[0].1));
}

#[test]
fn pawns_of_different_players_share_squares_too() {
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
    let pawns = 0..PAWN_COUNT;
    let mut actions = vec![Action::Continue, Action::Roll];
    actions.extend(
        pawns
            .clone()
            .skip(2)
            .flat_map(|p| [Action::Move(p), Action::Bank(p)]),
    );
    actions.extend(
        pawns
            .clone()
            .flat_map(|p| [Action::Pass(p), Action::ComeOut(p)]),
    );
    actions.extend(pawns.map(|to| Action::Give { from: 0, to }));
    for action in actions {
        assert_eq!(g.act(action_id(action)), v, "{action:?}");
    }
    for id in ["", "move 99", "answer 0", "no action"] {
        assert_eq!(g.act(id.into()), v, "{id}");
    }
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

/// A game where the teams have picked `names`, in order.
fn drafted(names: &[&str]) -> Arc<Game> {
    let game = Game::with_abilities(two_players(), 6, vec![]).unwrap();
    for name in names {
        let draft = game.view().draft.unwrap();
        let pawn = draft.pawns.iter().find(|p| p.ability.is_none()).unwrap();
        game.pick_ability(pawn.index, name.to_string());
    }
    game
}

#[test]
fn every_team_picks_before_the_match() {
    let game = Game::with_abilities(BoardConfig::default(), 6, vec![]).unwrap();
    let picks = game.view().pawns.len() as u32;
    let mut players = Vec::new();
    // Plain ones, that change nothing in the draft.
    let mut plain: Vec<String> = catalog::all()
        .map(|ability| ability.name.to_string())
        .skip_while(|name| name != "Reverse Gear")
        .take(picks as usize)
        .collect();
    plain.sort_unstable();
    for (i, name) in plain.iter().enumerate() {
        let view = game.view();
        assert!(!view.goes_on && view.actions.is_empty());
        let draft = view.draft.unwrap();
        players.push(draft.player);
        assert_eq!(draft.taken, plain[..i]);
        let pawn = draft.pawns.iter().find(|p| p.ability.is_none()).unwrap();
        if i > 0 {
            // It is taken: nothing happens.
            let again = game.pick_ability(pawn.index, plain[0].clone());
            assert_eq!(again.draft, Some(draft.clone()));
        }
        game.pick_ability(pawn.index, name.to_string());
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
    assert_eq!(all.len(), 249);
    assert_eq!(all[0].name, "Side Door");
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
    let view = game.act(square.id.clone());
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

/// For the first team, a nemesis, a pawn that starts on the board with another
/// one, and one that marks a safe square.
const TRAPPERS: [&str; 8] = [
    "Nemesis",
    "Reverse Gear",
    "Garrison",
    "Split Step",
    "Trapper",
    "Ferry",
    "Safe Hop",
    "Herder",
];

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
    let view = game.act(view.actions.iter().find(named).unwrap().id.clone());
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
            let mut all = catalog::all().map(|ability| ability.name.to_string());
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
                (Some(action), ..) => game.act(action.id.clone()),
                (_, Some(square), _) => game.act(square.id.clone()),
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
    for name in [
        "Double Pick",
        "Reverse Gear",
        "Veto",
        "Split Step",
        "Ferry",
        "Safe Hop",
    ] {
        let draft = game.view().draft.unwrap();
        let empty = draft.pawns.iter().find(|p| p.ability.is_none());
        views.push(game.pick_ability(empty.map_or(0, |p| p.index), name.into()));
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
    let names = [
        "Spare Pick",
        "Reverse Gear",
        "Split Step",
        "Ferry",
        "Safe Hop",
        "Herder",
        "Rendezvous",
        "Magnet",
    ];
    let config = BoardConfig {
        player_count: 2,
        ..BoardConfig::default()
    };
    let game = Game::with_abilities(config, 6, vec![]).unwrap();
    for name in names {
        let draft = game.view().draft.unwrap();
        let pawn = draft.pawns.iter().find(|p| p.ability.is_none()).unwrap();
        game.pick_ability(pawn.index, name.to_string());
    }
    assert!(game.view().draft.unwrap().can_skip);
    let draft = game.undo_pick().draft.unwrap();
    assert_eq!((draft.player, draft.can_skip), (2, false));
    assert!(!draft.taken.iter().any(|name| name == "Magnet"));
    // The match starts with the last pick, which stays.
    game.pick_ability(3, "Magnet".into());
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
    let after = game.pick_ability(0, "Reverse Gear".into()).draft;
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
    let view = game.act(view.squares[3].id.clone());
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
    let g = Game::with_abilities(two_players(), 6, vec![]).unwrap();
    g.pick_ability(1, "Personal Key".into());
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

#[test]
fn what_no_ability_is_called_cannot_be_picked() {
    let game = Game::with_abilities(two_players(), 6, vec![]).unwrap();
    let before = game.view();
    for name in ["", "side door", "Nothing", "41"] {
        assert_eq!(game.pick_ability(0, name.into()), before);
    }
}

#[test]
fn a_saved_match_has_its_abilities_by_name() {
    let saved = drafted(&TRAPPERS).save().unwrap();
    assert!(saved.contains("\"Trapper\""));
    let error = Game::resume(saved.replace("\"Trapper\"", "\"Nothing\"")).unwrap_err();
    assert_eq!(error.to_string(), "The saved match is damaged.");
}
