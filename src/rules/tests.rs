use super::model::SQUARE_CAPACITY;
use super::*;
use crate::config::BoardConfig;

const HOME: Pawn = Pawn {
    progress: None,
    points: 0,
    has_key: false,
    lapped: false,
    behind: 0,
};
/// Steps to the goal on the test board.
const GOAL: usize = 44;
/// Steps of a full lap on it, which ends on the entry.
const LAP: usize = 34;

fn at(progress: usize) -> Pawn {
    Pawn {
        progress: Some(progress),
        lapped: progress >= LAP,
        ..HOME
    }
}

/// A pawn that is in its second lap or a later one.
fn lapped(pawn: Pawn) -> Pawn {
    Pawn {
        lapped: true,
        ..pawn
    }
}

fn with(progress: usize, points: u32) -> Pawn {
    Pawn {
        points,
        ..at(progress)
    }
}

fn carrier(progress: usize) -> Pawn {
    Pawn {
        has_key: true,
        ..at(progress)
    }
}

/// Two players, 17 squares per row, safe on columns 6, 11 and 16. Players
/// start on their entry, column 16, so a square at `p` steps for player 1
/// is at `p + 17` for player 2, and a pawn enters its hallway after 34.
fn game(first: [Pawn; 4], second: [Pawn; 4]) -> Match {
    let config = BoardConfig {
        player_count: 2,
        ..BoardConfig::default()
    };
    let mut game = Match::new(Board::build(&config).unwrap());
    game.pawns = vec![first.to_vec(), second.to_vec()];
    game
}

fn no_duel() -> u32 {
    panic!("no duel expected")
}

#[test]
fn offered_ally_moves_use_team_bonus_synergies() {
    let mut g = game([at(1), at(2), at(2), with(5, 12)], [HOME; 4]);
    let charge = super::test_support::ability("Charge");
    g.abilities.set_kit((0, 3), vec![charge]);
    assert!(!g.can_offer((0, 0), 3));

    let open_road = super::test_support::ability("Open Road");
    g.abilities.set_kit((0, 1), vec![open_road]);
    assert!(g.can_offer((0, 0), 3));

    g.stage = Stage::Spend {
        value: 3,
        bonus: false,
    };
    g.act(
        Action::Use {
            pawn: 3,
            ability: charge,
        },
        &mut no_duel,
    );
    while g.asking().is_some() {
        g.answer(0, &mut no_duel);
    }
    assert_eq!(g.pawn((0, 0)).progress, Some(4));
}

#[test]
fn a_teammates_sprinter_boosts_an_unloaded_pawn() {
    let mut g = game([at(1), with(10, 4), HOME, HOME], [HOME; 4]);
    let sprinter = super::test_support::ability("Sprinter");
    g.abilities.set_kit((0, 1), vec![sprinter]);

    let boosted = g
        .plans((0, 0), 3, false)
        .into_iter()
        .find(|plan| plan.to == 7)
        .unwrap();
    assert!(!boosted.capture);
    assert!(boosted.used.contains(&((0, 1), sprinter)));

    g.pawns[0][0].points = 1;
    let loaded = g
        .plans((0, 0), 3, false)
        .into_iter()
        .find(|plan| plan.to == 4)
        .unwrap();
    assert!(loaded.capture);
    assert!(!loaded.used.contains(&((0, 1), sprinter)));
}

#[test]
fn hat_trick_moves_the_pawn_that_used_the_third_six() {
    let mut g = game([at(3), at(8), HOME, HOME], [HOME; 4]);
    let hat_trick = super::test_support::ability("Hat-trick");
    g.abilities.set_kit((0, 1), vec![hat_trick]);
    g.now.last_used = Some(0);

    g.punish().unwrap();

    assert_eq!(g.pawn((0, 0)).progress, Some(13));
    assert_eq!(g.pawn((0, 1)).progress, Some(8));
}

#[test]
fn a_teammates_tortoise_protects_unloaded_allies() {
    let mut g = game([at(1), at(8), HOME, HOME], [at(2), HOME, HOME, HOME]);
    let tortoise = super::test_support::ability("Tortoise");
    g.abilities.set_kit((0, 1), vec![tortoise]);
    let plan = g.plans((1, 0), 1, false).remove(0);

    assert!(g.is_shielded((0, 0), &plan));
    g.pawns[0][0].points = 1;
    assert!(!g.is_shielded((0, 0), &plan));
}

#[test]
fn a_teammates_safe_cracker_enables_safe_square_captures() {
    let mut g = game([at(6), at(10), HOME, HOME], [at(24), HOME, HOME, HOME]);
    let safe_cracker = super::test_support::ability("Safe Cracker");
    g.abilities.set_kit((0, 1), vec![safe_cracker]);
    let plan = g
        .plans((0, 0), 1, false)
        .into_iter()
        .find(|plan| plan.to == 7)
        .unwrap();

    assert!(g.victims(&plan).contains(&(1, 0)));
}

fn roll(game: &mut Match, value: u32) {
    game.roll(value, &mut no_duel);
}

fn act(game: &mut Match, action: Action) {
    assert!(
        game.options().contains(&action)
            || game.gifts().contains(&action)
            || action == Action::Continue && game.can_continue(),
        "{action:?} is not possible"
    );
    game.act(action, &mut no_duel);
}

/// Passes with these duel rolls, ours first, and checks all are used.
fn pass(game: &mut Match, to: usize, rolls: &[u32]) {
    let mut rolls = rolls.iter().copied();
    assert!(game.options().contains(&Action::Pass(to)));
    game.act(Action::Pass(to), &mut || rolls.next().unwrap());
    assert_eq!(rolls.next(), None);
}

#[test]
fn a_five_must_bring_a_pawn_out() {
    let mut g = game([at(3), HOME, HOME, HOME], [HOME; 4]);
    roll(&mut g, 5);
    assert_eq!(g.pawns[0], [at(3), at(0), HOME, HOME]);
    assert_eq!((g.turn, g.stage), (1, Stage::Roll));
}

#[test]
fn a_five_is_free_to_spend_when_the_start_is_full() {
    let mut g = game([at(0), at(0), HOME, HOME], [HOME; 4]);
    roll(&mut g, 5);
    assert!(g.options().contains(&Action::Bank(0)));
    // Full of a foe and an ally: the start is safe, so nobody is captured.
    let mut g = game([at(0), HOME, HOME, HOME], [at(17), HOME, HOME, HOME]);
    roll(&mut g, 5);
    assert_eq!(g.options(), [Action::Move(0), Action::Bank(0)]);
}

#[test]
fn coming_out_captures_a_carrier_on_the_start() {
    let mut g = game([HOME; 4], [carrier(17), HOME, HOME, HOME]);
    roll(&mut g, 5);
    assert_eq!(g.pawns[1][0], HOME);
    // The only pawn moves the 20.
    assert_eq!(g.pawns[0][0], at(20));
}

#[test]
fn a_six_rolls_again_however_it_is_spent() {
    let mut g = game([at(1), HOME, HOME, HOME], [HOME; 4]);
    roll(&mut g, 6);
    act(&mut g, Action::Bank(0));
    assert_eq!((g.turn, g.stage), (0, Stage::Roll));
    roll(&mut g, 6);
    act(&mut g, Action::Move(0));
    assert_eq!((g.turn, g.stage), (0, Stage::Roll));
    roll(&mut g, 1);
    act(&mut g, Action::Move(0));
    assert_eq!(g.turn, 1);
    assert_eq!(g.pawns[0][0], with(8, 6));
    // Even if there was nothing to spend it on.
    roll(&mut g, 6);
    assert_eq!((g.turn, g.stage), (1, Stage::Roll));
}

#[test]
fn a_six_passed_rolls_again() {
    let mut g = game([carrier(1), at(3), HOME, HOME], [HOME; 4]);
    roll(&mut g, 6);
    pass(&mut g, 1, &[]);
    assert_eq!((g.turn, g.stage), (0, Stage::Roll));
}

#[test]
fn a_third_six_sends_the_last_pawn_used_home() {
    let mut g = game([with(1, 2), at(2), HOME, HOME], [HOME; 4]);
    for _ in 0..2 {
        roll(&mut g, 6);
        act(&mut g, Action::Move(1));
    }
    roll(&mut g, 6);
    act(&mut g, Action::Bank(0));
    assert_eq!(g.pawns[0], [HOME, at(14), HOME, HOME]);
    assert_eq!((g.turn, g.stage), (1, Stage::Roll));
    // The count starts again with every turn.
    roll(&mut g, 1);
    roll(&mut g, 6);
    act(&mut g, Action::Move(1));
    assert_eq!((g.turn, g.stage), (0, Stage::Roll));
}

#[test]
fn a_third_six_after_a_pass_destroys_the_key() {
    let mut g = game([carrier(1), at(3), HOME, HOME], [HOME; 4]);
    for to in [1, 0, 1] {
        roll(&mut g, 6);
        pass(&mut g, to, &[]);
    }
    assert_eq!(g.pawns[0], [at(1), HOME, HOME, HOME]);
    assert_eq!(g.turn, 1);
}

#[test]
fn a_third_six_spares_a_pawn_at_the_goal() {
    let mut g = game([at(GOAL - 6), at(1), at(2), HOME], [HOME; 4]);
    g.now.sixes = 2;
    roll(&mut g, 6);
    act(&mut g, Action::Move(0));
    // The bonus is the last move, so that pawn pays.
    act(&mut g, Action::Move(1));
    assert_eq!(g.pawns[0], [at(GOAL), HOME, at(2), HOME]);

    let mut g = game([at(GOAL - 6), HOME, HOME, HOME], [HOME; 4]);
    g.now.sixes = 2;
    roll(&mut g, 6);
    assert_eq!(g.pawns[0][0], at(GOAL));
    assert_eq!(g.turn, 1);
}

#[test]
fn capturing_moves_any_pawn_twenty_and_wipes_the_points() {
    let mut g = game([at(1), at(4), HOME, HOME], [with(20, 9), HOME, HOME, HOME]);
    roll(&mut g, 2);
    act(&mut g, Action::Move(0));
    assert_eq!(g.pawns[1][0], HOME);
    let bonus = Stage::Spend {
        value: 20,
        bonus: true,
    };
    assert_eq!((g.turn, g.stage), (0, bonus));
    // Movement only: no banking.
    assert_eq!(g.options(), [Action::Move(0), Action::Move(1)]);
    act(&mut g, Action::Move(1));
    assert_eq!(g.pawns[0], [at(3), at(24), HOME, HOME]);
    assert_eq!(g.turn, 1);
}

#[test]
fn a_bonus_can_capture_and_earn_another() {
    let foes = [at(20), at(6), HOME, HOME];
    // 3 is player 2's 20, and 3 + 20 their 6.
    let mut g = game([at(1), HOME, HOME, HOME], foes);
    roll(&mut g, 2);
    act(&mut g, Action::Move(0));
    assert_eq!(g.pawns[1], [HOME; 4]);
    // 3 + 20 + 20, past the entry without a key: another lap.
    assert_eq!(g.pawns[0][0], lapped(at(9)));
}

#[test]
fn safe_squares_protect_loaded_pawns_but_not_the_carrier() {
    // 7 steps from the start is a safe square, player 2's 24.
    let mut g = game([at(5), HOME, HOME, HOME], [with(24, 9), HOME, HOME, HOME]);
    roll(&mut g, 2);
    act(&mut g, Action::Move(0));
    assert_eq!((g.pawns[0][0], g.pawns[1][0]), (at(7), with(24, 9)));

    let mut g = game([at(5), HOME, HOME, HOME], [carrier(24), HOME, HOME, HOME]);
    roll(&mut g, 2);
    act(&mut g, Action::Move(0));
    assert_eq!(g.pawns[1][0], HOME);
    assert_eq!(g.pawns[0][0], at(27));
}

#[test]
fn two_pawns_fill_a_square() {
    let mut g = game([at(5), at(7), HOME, HOME], [at(24), HOME, HOME, HOME]);
    roll(&mut g, 2);
    assert!(!g.options().contains(&Action::Move(0)));
    // They are not a barrier: a pawn can go past them.
    let mut g = game([at(5), at(7), HOME, HOME], [at(24), HOME, HOME, HOME]);
    roll(&mut g, 3);
    assert!(g.options().contains(&Action::Move(0)));
}

#[test]
fn a_barrier_blocks_every_pawn() {
    for value in [2, 3] {
        // A foe's, with points, off the safe squares.
        let mut g = game(
            [at(1), at(10), HOME, HOME],
            [with(20, 3), at(20), HOME, HOME],
        );
        roll(&mut g, value);
        assert!(!g.options().contains(&Action::Move(0)));
        // Its own.
        let mut g = game([at(1), at(3), at(3), HOME], [HOME; 4]);
        roll(&mut g, value);
        assert!(!g.options().contains(&Action::Move(0)));
    }
}

#[test]
fn a_six_must_break_a_barrier() {
    let pawns = [at(3), at(3), with(12, 2), HOME];
    let mut g = game(pawns, [HOME; 4]);
    roll(&mut g, 6);
    assert_eq!(g.options(), [Action::Move(0), Action::Move(1)]);
    act(&mut g, Action::Move(1));
    assert_eq!(g.pawns[0], [at(3), at(9), with(12, 2), HOME]);
    // Any other roll is free.
    let mut g = game(pawns, [HOME; 4]);
    roll(&mut g, 4);
    assert!(g.options().contains(&Action::Move(2)));
    assert!(g.options().contains(&Action::Bank(0)));
    // So is a 6 when the barrier cannot move,
    let mut g = game(pawns, [at(23), at(23), HOME, HOME]);
    roll(&mut g, 6);
    let options = [
        Action::Bank(0),
        Action::Bank(1),
        Action::Move(2),
        Action::Bank(2),
    ];
    assert_eq!(g.options(), options);
    // or when the carrier is one of the two.
    let mut g = game([carrier(3), at(3), at(12), HOME], [HOME; 4]);
    roll(&mut g, 6);
    assert!(g.options().contains(&Action::Move(2)));
}

#[test]
fn a_six_counts_as_seven_with_no_pawns_at_home() {
    let all_out = [at(1), at(4), at(12), at(GOAL)];
    let mut g = game(all_out, [HOME; 4]);
    roll(&mut g, 6);
    act(&mut g, Action::Move(0));
    assert_eq!(g.pawns[0][0], at(8));
    // It is still a 6: it rolls again.
    assert_eq!((g.turn, g.stage), (0, Stage::Roll));
    roll(&mut g, 6);
    act(&mut g, Action::Bank(1));
    assert_eq!(g.pawns[0][1], with(4, 7));

    // The key goes 7 squares too, but not with a pawn at home.
    for (last, reaches) in [(at(20), true), (HOME, false)] {
        let mut g = game([carrier(1), at(8), at(12), last], [HOME; 4]);
        roll(&mut g, 6);
        assert_eq!(g.options().contains(&Action::Pass(1)), reaches);
    }

    // A barrier breaks with a 7.
    let mut g = game([at(3), at(3), at(12), at(14)], [HOME; 4]);
    roll(&mut g, 6);
    act(&mut g, Action::Move(0));
    assert_eq!(g.pawns[0][0], at(10));
}

#[test]
fn a_carrier_forms_no_barrier_and_is_the_only_one_captured() {
    // On a safe square (24) and off it (20).
    for (from, theirs) in [(5, 24), (1, 20)] {
        let foes = [carrier(theirs), with(theirs, 4), HOME, HOME];
        let mut g = game([at(from), HOME, HOME, HOME], foes);
        roll(&mut g, 3);
        assert!(g.options().contains(&Action::Move(0)), "goes past");

        let mut g = game([at(from), at(12), HOME, HOME], foes);
        roll(&mut g, 2);
        act(&mut g, Action::Move(0));
        assert_eq!(g.pawns[1], [HOME, with(theirs, 4), HOME, HOME]);
        assert!(matches!(g.stage, Stage::Spend { bonus: true, .. }));
    }
}

#[test]
fn banking_builds_one_key_and_loses_the_rest() {
    let mut g = game([lapped(with(1, 12)), with(5, 3), HOME, HOME], [HOME; 4]);
    roll(&mut g, 4);
    act(&mut g, Action::Bank(0));
    assert_eq!(g.pawns[0], [lapped(carrier(1)), with(5, 3), HOME, HOME]);
    roll(&mut g, 1);
    // While there is a key, nobody banks.
    roll(&mut g, 1);
    assert_eq!(g.options(), [Action::Move(0), Action::Move(1)]);
}

#[test]
fn only_a_full_lap_lets_a_pawn_build_the_key() {
    // Just out of home, on the square where its hallway starts.
    let mut g = game([with(0, 12), HOME, HOME, HOME], [HOME; 4]);
    roll(&mut g, 4);
    act(&mut g, Action::Bank(0));
    assert_eq!(g.pawns[0][0], with(0, 14));
    roll(&mut g, 1);
    // No more points fit, so the roll can only move it.
    roll(&mut g, 4);
    assert_eq!(g.pawns[0][0], with(4, 14));
    let mut g = game([with(1, 14), with(1, 3), HOME, HOME], [HOME; 4]);
    assert_eq!(g.gifts(), [Action::Give { from: 0, to: 1 }]);
    act(&mut g, Action::Give { from: 0, to: 1 });
    assert_eq!(g.pawns[0][1], with(1, 14));

    // One step short of the lap, and then on the same square after it.
    let mut g = game([with(33, 14), HOME, HOME, HOME], [HOME; 4]);
    roll(&mut g, 1);
    assert_eq!(g.pawns[0][0], with(34, 14));
    roll(&mut g, 1);
    roll(&mut g, 1);
    act(&mut g, Action::Bank(0));
    assert_eq!(g.pawns[0][0], carrier(34));
}

#[test]
fn a_lap_counts_until_the_pawn_goes_home() {
    let mut g = game([with(33, 12), HOME, HOME, HOME], [HOME; 4]);
    roll(&mut g, 3);
    act(&mut g, Action::Move(0));
    assert_eq!(g.pawns[0][0], lapped(with(2, 12)));
    roll(&mut g, 1);
    roll(&mut g, 3);
    act(&mut g, Action::Bank(0));
    assert_eq!(g.pawns[0][0], lapped(carrier(2)));
    // At home it starts again.
    g.send_home((0, 0));
    assert_eq!(g.pawns[0][0], HOME);
}

#[test]
fn going_back_past_the_start_is_not_a_lap() {
    let who = (0, 0);
    let hop = |g: &mut Match, steps: i64| {
        g.hop(who, who, steps, false).ok();
    };
    let mut g = game([with(1, 12), HOME, HOME, HOME], [HOME; 4]);
    hop(&mut g, -3);
    assert_eq!(g.pawn(who).progress, Some(32));
    assert!(!g.has_lapped(who));
    // On its start again, and past it.
    hop(&mut g, 2);
    assert_eq!(g.pawn(who).progress, Some(34));
    assert!(!g.has_lapped(who) && g.waits_for_lap(who));
    hop(&mut g, 1);
    assert_eq!(g.pawn(who), with(1, 12));
    // Now a whole lap.
    hop(&mut g, 32);
    assert!(!g.has_lapped(who));
    hop(&mut g, 1);
    assert!(g.has_lapped(who));
    // Once done, going back does not undo it.
    hop(&mut g, -3);
    assert!(g.has_lapped(who));
}

#[test]
fn going_back_past_the_start_does_not_open_the_hallway() {
    let who = (0, 0);
    let mut g = game([carrier(1), at(5), HOME, HOME], [HOME; 4]);
    g.hop(who, who, -3, false).ok();
    assert_eq!(g.pawn(who).progress, Some(32));
    // Past its entry with the key, it starts its lap.
    roll(&mut g, 4);
    assert_eq!(g.destination(0), Some(2));
    act(&mut g, Action::Move(0));
    assert_eq!(g.pawn(who), carrier(2));
    // After the lap it goes in.
    let mut g = game([carrier(32), at(5), HOME, HOME], [HOME; 4]);
    roll(&mut g, 4);
    assert_eq!(g.destination(0), Some(36));
    // And one that has done it can go back and in again.
    let mut g = game([lapped(carrier(1)), at(5), HOME, HOME], [HOME; 4]);
    g.hop(who, who, -3, false).ok();
    roll(&mut g, 4);
    assert_eq!(g.destination(0), Some(36));
}

#[test]
fn a_jump_or_swap_back_past_the_start_is_not_a_lap() {
    let who = (0, 0);
    let mut g = game([at(2), at(31), HOME, HOME], [HOME; 4]);
    g.swap_places(who, (0, 1));
    assert_eq!(g.pawn(who).progress, Some(31));
    g.hop(who, who, 3, false).ok();
    assert_eq!(g.pawn(who).progress, Some(34));
    assert!(!g.has_lapped(who));
    // Back to where it was before.
    let mut g = game([at(2), HOME, HOME, HOME], [HOME; 4]);
    g.hop(who, who, -4, false).ok();
    assert_eq!(g.pawn(who).behind, 1);
    g.jump_to(who, 2, false).ok();
    assert_eq!(g.pawn(who), at(2));
    // Sent to its start, it has one lap to do and not two.
    g.hop(who, who, -4, false).ok();
    g.jump_to(who, 0, false).ok();
    assert_eq!(g.pawn(who), at(0));
}

#[test]
fn only_pawns_on_the_track_bank() {
    let mut g = game([at(34), at(35), at(GOAL), HOME], [HOME; 4]);
    roll(&mut g, 2);
    let options = [Action::Move(0), Action::Bank(0), Action::Move(1)];
    assert_eq!(g.options(), options);
}

#[test]
fn donating_is_free_and_any_time_in_the_turn() {
    let mut g = game([with(1, 9), with(1, 4), HOME, HOME], [HOME; 4]);
    let (there, back) = (
        Action::Give { from: 0, to: 1 },
        Action::Give { from: 1, to: 0 },
    );
    // Before the roll,
    act(&mut g, there);
    assert_eq!(g.pawns[0], [at(1), with(1, 13), HOME, HOME]);
    assert_eq!((g.turn, g.stage), (0, Stage::Roll));
    // with a roll to spend,
    roll(&mut g, 1);
    act(&mut g, back);
    assert_eq!(g.options().len(), 4);
    act(&mut g, Action::Bank(1));
    // and at the end, where 13 + 1 is still not a key.
    assert_eq!((g.turn, g.stage), (0, Stage::End));
    act(&mut g, there);
    assert_eq!(g.pawns[0], [at(1), with(1, 14), HOME, HOME]);
    act(&mut g, Action::Continue);
    assert_eq!((g.turn, g.stage), (1, Stage::Roll));
}

#[test]
fn donated_points_make_a_key_but_never_a_second_one() {
    let give = Action::Give { from: 0, to: 1 };
    let mut g = game([with(1, 9), lapped(with(1, 9)), HOME, HOME], [HOME; 4]);
    act(&mut g, give);
    assert_eq!(g.pawns[0], [at(1), lapped(carrier(1)), HOME, HOME]);

    let mut g = game([with(1, 9), with(1, 9), carrier(5), HOME], [HOME; 4]);
    assert_eq!(g.gifts(), []);
    g.pawns[0][1].points = 5;
    assert!(g.gifts().contains(&give));
}

#[test]
fn pawns_apart_or_in_the_hallway_give_nothing() {
    let g = game([with(1, 9), at(2), at(36), at(36)], [with(18, 3); 4]);
    assert_eq!(g.gifts(), []);
}

#[test]
fn the_key_is_handed_over_on_a_shared_square() {
    let mut g = game([carrier(1), with(1, 4), HOME, HOME], [HOME; 4]);
    // The points stay with their pawn: the carrier takes none.
    assert_eq!(g.gifts(), [Action::Give { from: 0, to: 1 }]);
    act(&mut g, Action::Give { from: 0, to: 1 });
    let taker = Pawn {
        has_key: true,
        ..with(1, 4)
    };
    assert_eq!(g.pawns[0], [at(1), taker, HOME, HOME]);
}

#[test]
fn a_pass_reaches_allies_both_ways_within_the_roll() {
    let team = [carrier(10), at(7), at(13), at(14)];
    let mut g = game(team, [HOME; 4]);
    roll(&mut g, 3);
    let options = g.options_of(0);
    let passes = [Action::Move(0), Action::Pass(1), Action::Pass(2)];
    assert_eq!(options, passes);
    pass(&mut g, 1, &[]);
    assert_eq!(g.pawns[0], [at(10), carrier(7), at(13), at(14)]);
    assert_eq!(g.turn, 1);
}

#[test]
fn a_pass_goes_on_past_the_start_of_the_track() {
    // Around the end of the ring, and never into the hallway.
    let mut g = game([carrier(16), at(18), at(36), HOME], [HOME; 4]);
    roll(&mut g, 6);
    assert_eq!(g.options_of(0), [Action::Move(0), Action::Pass(1)]);
}

#[test]
fn every_foe_in_between_duels_from_the_carrier_on() {
    // Player 1's 11 and 13, a barrier; those at the ends do not duel.
    let foes = [at(28), at(30), at(30), at(27)];
    let team = [carrier(10), at(14), HOME, HOME];
    let mut g = game(team, foes);
    roll(&mut g, 4);
    assert_eq!(g.pass_duels(1, 4), Some(vec![(1, 0), (1, 1), (1, 2)]));
    pass(&mut g, 1, &[2, 1, 6, 5, 3, 2]);
    assert_eq!(g.pawns[0], [at(10), carrier(14), HOME, HOME]);
    assert!(g.dueled);

    // A tie is lost, and the first loss ends it. The foe gets no bonus.
    let mut g = game(team, foes);
    roll(&mut g, 4);
    pass(&mut g, 1, &[2, 1, 4, 4]);
    assert_eq!(g.pawns[0], [at(10), at(14), HOME, HOME]);
    assert_eq!(g.pawns[1], foes);
    assert_eq!((g.turn, g.stage), (1, Stage::Roll));
}

#[test]
fn a_six_in_a_duel_is_not_a_turn_roll() {
    let foes = [at(28), HOME, HOME, HOME];
    let mut g = game([carrier(10), at(12), HOME, HOME], foes);
    roll(&mut g, 4);
    pass(&mut g, 1, &[6, 1]);
    assert_eq!((g.turn, g.now.sixes), (1, 0));
}

#[test]
fn the_gate_opens_once_and_only_for_the_carrier() {
    let mut g = game([carrier(33), at(33), HOME, HOME], [HOME; 4]);
    roll(&mut g, 3);
    // Without the key, another lap: 36 steps is the square at 2.
    assert_eq!((g.destination(0), g.destination(1)), (Some(36), Some(2)));
    act(&mut g, Action::Move(0));
    assert_eq!(g.pawns[0], [at(36), at(33), HOME, HOME]);
    roll(&mut g, 1);
    // It goes on without a key, and the team banks again.
    roll(&mut g, 2);
    let options = [Action::Move(0), Action::Move(1), Action::Bank(1)];
    assert_eq!(g.options(), options);
    assert_eq!(g.destination(1), Some(1));
}

#[test]
fn a_pawn_without_the_key_laps_for_ever() {
    let g = game([HOME; 4], [HOME; 4]);
    for steps in 0..200 {
        let end = g.board.advance(0, steps, false).unwrap();
        assert!(end <= 34);
        let index = g.board.track_index(0, end);
        assert_eq!(index, Some((16 + steps) % 34));
    }
    // And meets its entry again a lap after the last time.
    assert_eq!(g.board.advance(34, 34, false), Some(34));
}

#[test]
fn the_goal_needs_the_exact_roll_and_moves_ten() {
    let mut g = game([at(GOAL - 2), at(1), at(4), HOME], [HOME; 4]);
    roll(&mut g, 3);
    assert_eq!(g.destination(0), None);
    let mut g = game([at(GOAL - 2), at(1), at(4), HOME], [HOME; 4]);
    roll(&mut g, 2);
    act(&mut g, Action::Move(0));
    assert_eq!(g.options(), [Action::Move(1), Action::Move(2)]);
    act(&mut g, Action::Move(2));
    assert_eq!(g.pawns[0], [at(GOAL), at(1), at(14), HOME]);
    assert_eq!(g.turn, 1);
}

#[test]
fn a_bonus_nobody_can_move_is_lost() {
    let mut g = game([at(GOAL - 2), HOME, HOME, HOME], [HOME; 4]);
    roll(&mut g, 2);
    assert_eq!((g.turn, g.stage), (1, Stage::Roll));
}

#[test]
fn four_pawns_at_the_goal_win_at_once() {
    let mut g = game([at(GOAL), at(GOAL), at(GOAL), at(GOAL - 7)], [HOME; 4]);
    roll(&mut g, 6);
    assert_eq!((g.turn, g.stage), (0, Stage::Over));
    assert_eq!(g.message(), "Player 1 wins!");
    roll(&mut g, 5);
    assert_eq!(g.pawns[1], [HOME; 4]);
}

/// Random games end, and no state on the way breaks the rules.
#[test]
fn random_games_keep_the_rules_and_end() {
    // A fixed sequence (xorshift), so a failure repeats.
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 33) as usize % n
    };
    for players in [2, 3, 6].repeat(10) {
        let config = BoardConfig {
            player_count: players,
            ..BoardConfig::default()
        };
        let mut g = Match::new(Board::build(&config).unwrap());
        let mut actions = 0;
        while g.stage != Stage::Over {
            actions += 1;
            assert!(actions < 200_000, "the game does not end");
            if g.stage == Stage::Roll {
                let value = random(6) as u32 + 1;
                g.roll(value, &mut || random(6) as u32 + 1);
            } else {
                let mut choices = g.options();
                choices.extend(g.gifts());
                if g.can_continue() {
                    choices.push(Action::Continue);
                }
                let choice = choices[random(choices.len())];
                g.act(choice, &mut || random(6) as u32 + 1);
            }
            for (player, team) in g.pawns.iter().enumerate() {
                assert!(team.iter().filter(|p| p.has_key).count() <= 1);
                for (pawn, p) in team.iter().enumerate() {
                    assert!(p.points < g.key_points());
                    let loaded = p.has_key || p.points > 0;
                    assert!(!loaded || g.on_track(player, pawn).is_some());
                    let Some(progress) = p.progress else { continue };
                    if progress < g.board.trip_length() {
                        let square = g.board.cell_at(player, progress);
                        let sharing = g.all_pawns().filter(|&(t, q)| {
                            let other = g.pawns[t][q].progress;
                            other.and_then(|o| g.board.cell_at(t, o)) == square
                        });
                        assert!(sharing.count() <= SQUARE_CAPACITY);
                    }
                }
            }
        }
    }
}
