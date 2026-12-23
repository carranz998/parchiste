//! Matches with automatic players.

use super::ability_tests::{board, board_for, step, Luck};
use super::*;

/// Does one thing for whoever has to. false if the game is over.
fn play(g: &mut Match, luck: &mut Luck, die: &mut Luck) -> bool {
    g.auto_reply(&mut || die.die());
    if g.asking().is_none() && g.is_automatic(g.turn) {
        g.auto_act(&mut || die.die());
        return g.stage != Stage::Over;
    }
    step(g, luck, die)
}

fn finish(g: &mut Match, seed: u64) -> usize {
    let (mut luck, mut die) = (Luck::new(seed), Luck::new(seed + 1000));
    for _ in 0..60_000 {
        if !play(g, &mut luck, &mut die) {
            return g.turn;
        }
    }
    panic!("seed {seed} does not end: {}", g.message());
}

#[test]
fn automatic_players_beat_random_ones() {
    let mut won = 0;
    for seed in 0..20 {
        let mut g = Match::new(board(2));
        // Going first is no help.
        let me = seed as usize % 2;
        g.automatic = [me].into();
        won += usize::from(finish(&mut g, seed) == me);
    }
    assert!(won >= 17, "won {won} of 20");
}

#[test]
fn automatic_players_draft_and_finish_a_match_alone() {
    for seed in 0..12 {
        let players = 2 + seed as usize % 3;
        let mut g = Match::with_draft(board(players));
        g.automatic = (0..players).collect();
        finish(&mut g, seed);
        assert_eq!(g.homes(g.turn), PAWN_COUNT);
    }
}

#[test]
fn teams_of_any_size_finish_a_match() {
    for pawns in 1..=crate::config::MAX_PAWN_COUNT {
        for by_itself in [true, false] {
            let mut g = Match::new(board_for(2, pawns as u32));
            if by_itself {
                g.automatic = (0..2).collect();
            }
            finish(&mut g, pawns as u64);
            assert!(g.pawns.iter().all(|team| team.len() == pawns));
            assert_eq!(g.homes(g.turn), pawns);
        }
    }
}

#[test]
fn teams_of_any_size_can_have_any_ability() {
    for pawns in [1, 2, 3, 5, 8] {
        for seed in 0..60 {
            let mut g = Match::new(board_for(3, pawns));
            let mut luck = Luck::new(seed);
            for who in g.all_pawns().collect::<Vec<_>>() {
                let id = luck.below(catalog::COUNT) as u16 + 1;
                g.set_kit(who, vec![id]);
            }
            let mut die = Luck::new(seed + 500);
            g.go(Todo::Start, &mut || die.die());
            // Long enough to use them, whether it ends or not.
            for _ in 0..1500 {
                if !step(&mut g, &mut luck, &mut die) {
                    break;
                }
            }
        }
    }
}

#[test]
fn an_automatic_player_takes_the_win() {
    let mut g = Match::new(board(2));
    g.automatic = [0].into();
    let trip = g.board.trip_length();
    let places = [trip, trip, trip, trip - 3];
    for (pawn, place) in g.pawns[0].iter_mut().zip(places) {
        pawn.progress = Some(place);
    }
    g.auto_act(&mut || 3);
    assert_eq!((g.stage, g.turn), (Stage::Over, 0));
}

#[test]
fn an_automatic_player_captures_when_it_can() {
    let mut g = Match::new(board(2));
    g.automatic = [0].into();
    g.pawns[0][0].progress = Some(1);
    g.pawns[0][1].progress = Some(8);
    g.pawns[1][0].progress = Some(20);
    // Both can move, but only the first one captures.
    g.auto_act(&mut || 2);
    assert!(matches!(g.stage, Stage::Spend { value: 2, .. }));
    assert_eq!(g.message(), "Player 1 decides what to do with the 2");
    g.auto_act(&mut || 2);
    assert_eq!(g.pawns[1][0].progress, None);
}

/// Not a check: how long the slowest step takes, with
/// `cargo test --release slowest_step -- --ignored --nocapture`.
#[test]
#[ignore]
fn slowest_step() {
    for (players, pawns) in [(2, 4), (6, 4), (15, 4), (6, 8), (15, 8)] {
        let mut g = Match::with_draft(board_for(players, pawns));
        let players = players as usize;
        g.automatic = (0..players).collect();
        let mut die = Luck::new(7);
        let mut times = Vec::new();
        for _ in 0..3000 {
            let start = std::time::Instant::now();
            g.auto_reply(&mut || die.die());
            g.auto_act(&mut || die.die());
            g.take_walks();
            times.push(start.elapsed());
        }
        times.sort();
        println!(
            "{players} players of {pawns}: median {:?}, 99% {:?}, slowest {:?}",
            times[1500], times[2970], times[2999]
        );
    }
}
