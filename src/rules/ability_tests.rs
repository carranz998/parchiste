//! Random games with every ability, and tests of some of them.

use super::effects::Kind;
use super::model::{CAPTURE_BONUS, SQUARE_CAPACITY};
use super::test_support::{
    abilities, ability, any_ability, board, board_for, step, Luck, PAWN_COUNT,
};
use super::turn_state::Bonus;
use super::*;

/// Puts the pawns anywhere, with points and keys.
fn scatter(g: &mut Match, luck: &mut Luck) {
    let trip = g.board.trip_length();
    let entry = g.board.entry_steps();
    for who in g.all_pawns().collect::<Vec<_>>() {
        let place = match luck.below(12) {
            0 | 1 => None,
            2 => Some(entry + 1 + luck.below(trip - entry - 1)),
            3 if who.1 > 0 => Some(trip),
            4 | 5 => Some(entry - luck.below(12)),
            _ => Some(luck.below(entry + 1)),
        };
        g.pawns[who.0][who.1] = Pawn::default();
        let Some(place) = place else { continue };
        if place < trip && !g.pawns_at(who.0, place, Some(who)).is_empty() {
            continue;
        }
        g.pawns[who.0][who.1].progress = Some(place);
        // So that they can build the key; those that come out later cannot.
        g.pawns[who.0][who.1].lapped = true;
    }
    for team in 0..g.pawns.len() {
        let on = g.team_on(team);
        if on.is_empty() {
            continue;
        }
        if luck.below(2) == 0 {
            let who = on[luck.below(on.len())];
            g.pawns[who.0][who.1].has_key = true;
        } else {
            for who in on {
                g.pawns[who.0][who.1].points = luck.below(g.key_points() as usize) as u32;
            }
        }
    }
}

fn check(g: &Match, what: &str) {
    if g.asking().is_some() {
        // In the middle of an action.
        return;
    }
    for who in g.all_pawns() {
        let p = g.pawn(who);
        let kits = || format!("{what}: {who:?} {:?}", g.abilities.kits());
        assert!(
            p.behind == 0 || p.progress.is_some_and(|at| at <= g.board.entry_steps()),
            "{what}: {who:?} is in its hallway without a lap"
        );
        assert!(
            !(p.has_key || p.points > 0) || g.cell(who).is_some() || p.progress.is_none(),
            "{}",
            kits()
        );
        assert!(
            !p.has_key || p.progress.is_some_and(|at| at <= g.board.entry_steps()),
            "{}",
            kits()
        );
        let Some(at) = p.progress else { continue };
        assert!(at <= g.board.trip_length(), "{}", kits());
        if at < g.board.trip_length() {
            let there = g.pawns_at(who.0, at, None);
            assert!(there.len() <= SQUARE_CAPACITY, "{} {there:?}", kits());
        }
    }
    for team in &g.pawns {
        let keys = team.iter().filter(|p| p.has_key).count();
        let two = !g.abilities.is_empty();
        assert!(
            keys <= 1 + usize::from(two),
            "{what}: {keys} keys {:?}",
            g.abilities.kits()
        );
    }
}

/// Plays a game, and returns the abilities that did something.
fn run(mut g: Match, seed: u64, anywhere: bool, actions: usize) -> BTreeSet<AbilityRef> {
    let mut luck = Luck::new(seed);
    let mut die = Luck::new(seed ^ 1);
    g.turns[0] = 0;
    g.go(Todo::Start, &mut || die.die());
    let mut scattered = !anywhere;
    for action in 0..actions {
        if !scattered && g.asking().is_none() {
            scattered = true;
            scatter(&mut g, &mut luck);
            g.stage = Stage::Roll;
        }
        let what = format!("action {action}: {}", g.message());
        if !step(&mut g, &mut luck, &mut die) {
            break;
        }
        g.take_walks();
        check(&g, &format!("{what} -> {}", g.message()));
    }
    g.fired
}

/// Plays `games` from anywhere, each ability in as many as the others, and
/// returns those that did something.
fn play(shard: u64, games: usize, actions: usize) -> BTreeSet<AbilityRef> {
    let mut luck = Luck::new(shard);
    let mut fired = BTreeSet::new();
    let boards = [board(2), board(3)];
    let mut deck: Vec<AbilityRef> = Vec::new();
    let mut failed = 0;
    for game in 0..games {
        let players = 2 + usize::from(game % 4 == 3);
        let mut g = Match::new(boards[players - 2].clone());
        for who in g.all_pawns().collect::<Vec<_>>() {
            if deck.is_empty() {
                deck = catalog::all().collect();
                for i in (1..deck.len()).rev() {
                    deck.swap(i, luck.below(i + 1));
                }
            }
            let ability = deck.pop().unwrap();
            g.abilities.set_kit(who, vec![ability]);
            g.draft.forbid(ability);
        }
        let seed = luck.below(usize::MAX) as u64;
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(g, seed, game % 5 != 0, actions)
        }));
        match done {
            Ok(more) => fired.extend(more),
            Err(_) => failed += 1,
        }
        assert!(failed < 8, "too many failures");
    }
    assert_eq!(failed, 0, "some games broke");
    fired
}

macro_rules! shards {
    ($($name:ident $n:expr;)*) => {$(
        #[test]
        fn $name() {
            let fired = play($n, 750, 120);
            if let Ok(dir) = std::env::var("FIRED") {
                let text: Vec<String> = fired.iter().map(|ability| ability.name.to_string()).collect();
                std::fs::write(format!("{dir}/{}", $n), text.join("\n")).unwrap();
            }
        }
    )*};
}

shards! {
    random_games_with_abilities_1 1;
    random_games_with_abilities_2 2;
    random_games_with_abilities_3 3;
    random_games_with_abilities_4 4;
    random_games_with_abilities_5 5;
    random_games_with_abilities_6 6;
    random_games_with_abilities_7 7;
    random_games_with_abilities_8 8;
}

/// Puts the pawns near each other, so that they meet.
fn crowd(g: &mut Match, luck: &mut Luck) {
    let (ring, trip) = (g.ring(), g.board.trip_length());
    let entry = g.board.entry_steps();
    let team = luck.below(g.pawns.len());
    let centre = match luck.below(4) {
        0 => g.start(team),
        1 | 2 => g.gate(team),
        _ => luck.below(ring),
    };
    let width = [4, 8, 14][luck.below(3)];
    for who in g.all_pawns().collect::<Vec<_>>() {
        g.pawns[who.0][who.1] = Pawn::default();
        let place = match luck.below(16) {
            0 | 1 => continue,
            2 => entry + 1 + luck.below(trip - entry - 1),
            3 | 4 if g.homes(who.0) < 3 => trip,
            _ => {
                let cell = g.shift(centre, luck.below(width) as i64 - width as i64 / 2);
                let at = g.dist(g.start(who.0), cell);
                if at > entry {
                    continue;
                }
                at
            }
        };
        let there = g.pawns_at(who.0, place, Some(who));
        let room = there.is_empty() || (there.len() == 1 && luck.below(2) == 0);
        if place == trip || room {
            g.pawns[who.0][who.1].progress = Some(place);
        }
    }
    for team in 0..g.pawns.len() {
        let on = g.team_on(team);
        let key = luck.below(3) > 0;
        for (i, &who) in on.iter().enumerate() {
            let most = g.key_points() as usize;
            let pawn = &mut g.pawns[who.0][who.1];
            if key && i == 0 {
                pawn.has_key = true;
            } else if luck.below(3) > 0 {
                pawn.points = luck.below(most) as u32;
            }
        }
        // The carrier can be any of them.
        if key && on.len() > 1 {
            let other = on[luck.below(on.len())];
            let (a, b) = (on[0].1, other.1);
            let place = (g.pawns[team][a].progress, g.pawns[team][b].progress);
            (g.pawns[team][a].progress, g.pawns[team][b].progress) = (place.1, place.0);
        }
    }
    // So that they can build the key; those that come out later cannot.
    for pawn in g.pawns.iter_mut().flatten() {
        pawn.lapped = pawn.progress.is_some();
    }
}

/// What can be told apart from outside.
fn look(g: &Match) -> String {
    let ask = g.asking().map(|a| (a.player, a.choices.len()));
    let tokens: Vec<_> = g.tokens.iter().map(|t| (t.cell, t.ability)).collect();
    let bonus = (&g.now.bonuses.len(), &g.now.extra, g.now.encore, &g.costs);
    let (options, extras) = if ask.is_none() {
        (g.options(), g.extras())
    } else {
        Default::default()
    };
    let costs: Vec<u32> = g.all_pawns().map(|p| g.key_cost(p)).collect();
    format!(
        "{:?} {} {:?} {} {ask:?} {tokens:?} {bonus:?} {options:?} {extras:?} {costs:?}",
        g.pawns,
        g.turn,
        g.stage,
        g.effects.len()
    )
}

/// A number for a name, always the same (FNV-1a).
fn seed_of(name: &str) -> u64 {
    let add = |hash: u32, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    name.bytes().fold(0x811c_9dc5, add).into()
}

/// Plays the same with an ability and without it, until something differs.
fn matters_in(ability: AbilityRef, trials: impl Iterator<Item = usize>) -> Option<usize> {
    let boards = [board(2), board(3)];
    for trial in trials {
        let mut luck = Luck::new(seed_of(ability.name()) << 32 | trial as u64);
        for _ in 0..4 {
            luck.die();
        }
        let players = 2 + usize::from(trial % 8 == 7);
        let mut without = Match::new(boards[players - 2].clone());
        crowd(&mut without, &mut luck);
        without.turns.fill(luck.below(3) as u32 + 1);
        without.turn = luck.below(players);
        let owner = (luck.below(players), luck.below(PAWN_COUNT));
        // Bonuses are rare, so some games start with one.
        if trial % 4 > 1 && without.homes(without.turn) < PAWN_COUNT {
            let bonus = Bonus {
                n: [10, 20][luck.below(2)],
                earner: luck.below(PAWN_COUNT),
                capture: luck.below(2) == 0,
                own: false,
            };
            without.roll = Some(3);
            without.now.bonus = Some(bonus);
            without.stage = Stage::Spend {
                value: bonus.n,
                bonus: true,
            };
        }
        // Half of the times the others have abilities too.
        if trial % 2 == 1 {
            for who in without.all_pawns().collect::<Vec<_>>() {
                if who != owner {
                    let other = any_ability(&mut luck);
                    without.abilities.set_kit(who, vec![other]);
                }
            }
        }
        let mut with = without.clone();
        with.abilities.set_kit(owner, vec![ability]);
        // One that does nothing on the board.
        without
            .abilities
            .set_kit(owner, vec![super::test_support::ability("Spare Pick")]);
        let seed = luck.below(usize::MAX) as u64;
        if with.homes(with.turn) == PAWN_COUNT {
            continue;
        }
        let play = |g: &mut Match, choices: &mut Luck, die: &mut Luck| {
            let mut roll = || die.die();
            if let Some(ask) = g.asking() {
                let n = ask.choices.len();
                g.answer(choices.below(n), &mut roll);
                return;
            }
            if g.stage == Stage::Roll {
                let value = roll();
                g.roll(value, &mut roll);
                return;
            }
            let mut all = g.options();
            all.extend(g.extras());
            let passes: Vec<_> = all
                .iter()
                .filter(|a| matches!(a, Action::Pass(_)))
                .copied()
                .collect();
            if !passes.is_empty() && choices.below(2) == 0 {
                all = passes;
            }
            if g.can_continue() {
                all.push(Action::Continue);
            }
            if !all.is_empty() {
                g.act(all[choices.below(all.len())], &mut roll);
            }
        };
        let mut lucks = [
            Luck::new(seed),
            Luck::new(seed ^ 1),
            Luck::new(seed),
            Luck::new(seed ^ 1),
        ];
        for _ in 0..12 {
            if look(&with) != look(&without) {
                return Some(trial);
            }
            if with.stage == Stage::Over {
                break;
            }
            let [a, b, c, d] = &mut lucks;
            play(&mut with, a, b);
            play(&mut without, c, d);
        }
    }
    None
}

fn matters(ability: AbilityRef, trials: usize) -> bool {
    matters_in(ability, 0..trials).is_some()
}

/// Those that only work before the match, or only show something.
const ELSEWHERE: &[&str] = &[
    "Nemesis",
    "Double Pick",
    "Veto",
    "Garrison",
    "Starter Key",
    "Spare Pick",
    "Apprentice",
];

// Some abilities that random games seldom reach.

/// Two players: each pawn as (steps from its start, points, key) with its
/// abilities. Player 1 has to move.
type Setup<'a> = [(usize, u32, bool, &'a [&'a str]); PAWN_COUNT];
const HOME: usize = usize::MAX;
const NOBODY: (usize, u32, bool, &[&str]) = (HOME, 0, false, &[]);

fn set(teams: [Setup; 2]) -> Match {
    let mut g = Match::new(board(2));
    for (team, pawns) in teams.iter().enumerate() {
        for (i, &(at, points, has_key, kit)) in pawns.iter().enumerate() {
            g.pawns[team][i] = Pawn {
                progress: (at != HOME).then_some(at),
                points,
                has_key,
                lapped: at != HOME,
                behind: 0,
            };
            g.abilities.set_kit((team, i), abilities(kit));
        }
    }
    g.turns.fill(3);
    g
}

/// Where player 2's pawns have to be to share a square of player 1.
fn across(at: usize) -> usize {
    let g = Match::new(board(2));
    g.dist(g.start(1), g.shift(g.start(0), at as i64))
}

/// A square where the ones 3 and 22 steps on are not safe.
fn plain_stretch(g: &Match) -> usize {
    (12..g.ring() / 2)
        .find(|&at| {
            [3, 22]
                .iter()
                .all(|n| !g.is_safe(g.shift(g.start(0), at as i64 + n)))
        })
        .unwrap()
}

fn never() -> u32 {
    panic!("no die is due")
}

/// A pawn of player 1 is `steps` behind one of player 2.
fn duel_ground(steps: usize, ours: &[&str], theirs: &[&str], more: [&[&str]; 2]) -> (Match, usize) {
    let at = plain_stretch(&Match::new(board(2)));
    let to = at + steps;
    let other = |kit| (Match::new(board(2)).ring() / 2 + 20, 0, false, kit);
    let g = set([
        [
            (at, 0, false, ours),
            (HOME, 0, false, more[0]),
            NOBODY,
            NOBODY,
        ],
        [
            (across(to), 5, false, theirs),
            other(more[1]),
            NOBODY,
            NOBODY,
        ],
    ]);
    (g, to)
}

#[test]
fn a_plain_capture_works_on_the_test_ground() {
    let (mut g, to) = duel_ground(3, &[], &[], [&[], &[]]);
    // Another pawn could use the bonus, so it waits.
    g.pawns[0][1].progress = Some(1);
    g.roll(3, &mut never);
    assert_eq!(g.destination(0), Some(to));
    g.act(Action::Move(0), &mut never);
    assert_eq!(g.pawns[0][0].progress, Some(to));
    assert_eq!(g.pawns[1][0], Pawn::default());
    assert_eq!(
        g.stage,
        Stage::Spend {
            value: CAPTURE_BONUS,
            bonus: true
        }
    );
}

/// Dice that fall as told.
fn dice(values: &[u32]) -> impl FnMut() -> u32 + '_ {
    let mut values = values.iter();
    move || *values.next().expect("one more die than expected")
}

/// Player 1's carrier is four squares behind an ally, with a foe halfway.
fn pass_ground(from: &[&str], to: &[&str], foe: &[&str], foe_mate: &[&str]) -> Match {
    let at = plain_stretch(&Match::new(board(2)));
    let mut g = set([
        [(at, 0, true, from), (at + 4, 0, false, to), NOBODY, NOBODY],
        [
            (across(at + 2), 0, false, foe),
            (HOME, 0, false, foe_mate),
            NOBODY,
            NOBODY,
        ],
    ]);
    g.roll(4, &mut never);
    g
}

/// The pass, with these dice. true if the ally gets the key.
fn passes(g: &mut Match, rolls: &[u32]) -> bool {
    g.act(Action::Pass(1), &mut dice(rolls));
    assert!(g.asking().is_none(), "{:?}", g.message());
    g.pawns[0][1].has_key
}

#[test]
fn a_plain_pass_needs_the_higher_die() {
    for (ours, theirs, wins) in [(4, 3, true), (3, 3, false), (2, 3, false)] {
        let mut g = pass_ground(&[], &[], &[], &[]);
        assert_eq!(passes(&mut g, &[ours, theirs]), wins);
        // Lost, it is no more.
        assert_eq!(g.team_key(0), wins);
    }
}

#[test]
fn abilities_change_the_duels_of_a_pass() {
    // Ghost Pass has no first duel, and Heavy Presence duels twice.
    assert!(passes(
        &mut pass_ground(&["Ghost Pass"], &[], &[], &[]),
        &[]
    ));
    let twice = &["Heavy Presence"];
    assert!(passes(
        &mut pass_ground(&[], &[], twice, &[]),
        &[4, 3, 5, 1]
    ));
    assert!(!passes(
        &mut pass_ground(&[], &[], twice, &[]),
        &[4, 3, 1, 5]
    ));
    assert!(passes(
        &mut pass_ground(&["Ghost Pass"], &[], twice, &[]),
        &[4, 3]
    ));
    // Boomerang keeps the key of a lost one.
    let mut g = pass_ground(&["Boomerang"], &[], &[], &[]);
    assert!(!passes(&mut g, &[1, 5]));
    assert!(g.pawns[0][0].has_key);
    // Punisher sends home who won it, and Pick-Six who was to get the key.
    let mut g = pass_ground(&[], &["Punisher"], &[], &[]);
    assert!(!passes(&mut g, &[1, 5]));
    assert!(g.at_home((1, 0)) && !g.at_home((0, 1)));
    let mut g = pass_ground(&[], &[], &["Pick-Six"], &[]);
    g.act(Action::Pass(1), &mut dice(&[1, 5]));
    assert!(g.at_home((0, 1)));
}

#[test]
fn a_lost_duel_can_be_rolled_again_or_lost_for_sure() {
    // Steady Nerve, of the pawn that gets the key.
    for (again, wins) in [(5, true), (2, false)] {
        let mut g = pass_ground(&[], &["Steady Nerve"], &[], &[]);
        g.act(Action::Pass(1), &mut dice(&[1, 4, again]));
        assert_eq!(g.asking().map(|a| a.player), Some(0));
        g.answer(0, &mut dice(&[again]));
        assert_eq!(g.pawns[0][1].has_key, wins);
    }
    // Fixed Guard, of the foe: its roll counts as 4.
    let mut g = pass_ground(&[], &[], &["Fixed Guard"], &[]);
    g.act(Action::Pass(1), &mut dice(&[4]));
    assert_eq!(g.asking().map(|a| a.player), Some(1));
    g.answer(0, &mut never);
    assert!(!g.team_key(0));
}

#[test]
fn foes_can_forbid_a_pass() {
    // Smoke near the carrier, and Cutoff on the way.
    for (name, forbids) in [("Smoke", true), ("Cutoff", true), ("Fixed Guard", false)] {
        let g = pass_ground(&[], &[], &[name], &[]);
        assert_eq!(!g.options().contains(&Action::Pass(1)), forbids, "{name}");
    }
}

/// The way of using an ability without the roll, if the pawn has one now.
fn using(pawn: usize, name: &str) -> Action {
    Action::Use {
        pawn,
        ability: ability(name),
    }
}

#[test]
fn rendezvous_stops_early_with_an_ally_or_on_a_safe_square() {
    let at = plain_stretch(&Match::new(board(2)));
    let mut g = set([
        [
            (at, 0, false, &["Rendezvous"]),
            (at + 2, 0, false, &[]),
            NOBODY,
            NOBODY,
        ],
        [NOBODY; PAWN_COUNT],
    ]);
    g.roll(6, &mut never);
    let stops: Vec<usize> = g
        .options()
        .iter()
        .filter_map(|o| match *o {
            Action::Step { pawn: 0, to, .. } => Some(to),
            _ => None,
        })
        .collect();
    let safe = |to: usize| g.is_safe(g.shift(g.start(0), to as i64));
    let expected: Vec<usize> = (at + 1..at + 6)
        .filter(|&to| to == at + 2 || safe(to))
        .collect();
    assert_eq!(stops, expected);
    let stop = Action::Step {
        pawn: 0,
        ability: ability("Rendezvous"),
        to: at + 2,
    };
    g.act(stop, &mut never);
    assert_eq!(g.mates((0, 0)), [(0, 1)]);
    assert!(g.abilities.is_spent((0, 0), ability("Rendezvous")));
}

#[test]
fn ghost_only_lets_unloaded_teammates_pass_barriers() {
    let at = plain_stretch(&Match::new(board(2)));
    for (points, has_key, can_pass) in [(0, false, true), (1, false, false), (0, true, false)] {
        let mut g = set([
            [
                (at, points, has_key, &["Ghost"]),
                (at + 2, 0, false, &[]),
                (at + 2, 0, false, &[]),
                NOBODY,
            ],
            [NOBODY; PAWN_COUNT],
        ]);
        g.roll(4, &mut never);
        assert_eq!(g.options().contains(&Action::Move(0)), can_pass);
    }
}

#[test]
fn captured_pawns_have_the_last_word() {
    // Tough stays, without its points.
    let (mut g, to) = duel_ground(3, &[], &["Tough"], [&[], &[]]);
    g.pawns[1][0].points = 14;
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert_eq!(g.pawns[1][0].progress, Some(across(to)));
    assert_eq!(g.points((1, 0)), 0);
    // Return Address sends its captor back, before the bonus.
    let (mut g, to) = duel_ground(3, &[], &["Return Address"], [&[], &[]]);
    g.pawns[0][1].progress = Some(1);
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert!(g.at_home((1, 0)));
    assert_eq!(g.pawns[0][0].progress, Some(to - 3));
    // Duelist wins its duel, or loses it.
    for (rolls, wins) in [([2, 5], false), ([5, 2], true)] {
        let (mut g, _) = duel_ground(3, &[], &["Duelist"], [&[], &[]]);
        g.pawns[0][1].progress = Some(1);
        g.roll(3, &mut never);
        g.act(Action::Move(0), &mut dice(&rolls));
        assert_eq!(g.at_home((0, 0)), wins);
        assert_eq!(g.at_home((1, 0)), !wins);
    }
    // Curse silences its captor for the rest of the game.
    let (mut g, _) = duel_ground(3, &["Reverse Gear"], &["Curse"], [&[], &[]]);
    g.pawns[0][1].progress = Some(1);
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert!(g.is_mute((0, 0)));
}

#[test]
fn a_stopped_capture_leaves_the_roll() {
    let (mut g, _) = duel_ground(3, &[], &["Stand Down"], [&[], &[]]);
    g.pawns[1][0].points = 14;
    g.pawns[0][1].progress = Some(1);
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert_eq!(g.asking().map(|a| a.player), Some(1));
    g.answer(0, &mut never);
    assert!(!g.at_home((1, 0)));
    assert!(matches!(g.stage, Stage::Spend { value: 3, .. }));
    assert!(!g.options().contains(&Action::Move(0)));
}

#[test]
fn turns_are_added_and_skipped() {
    let team = |kit| [(20, 14, false, kit), NOBODY, NOBODY, NOBODY];
    // Extra Time: player 1 plays again, once.
    let mut g = set([team(&["Extra Time"]), team(&[])]);
    g.act(using(0, "Extra Time"), &mut never);
    g.pawns[0][0].points = 0;
    for turn in [0, 1, 0] {
        g.roll(1, &mut never);
        g.act(Action::Move(0), &mut never);
        assert_eq!((g.turn, g.stage), (turn, Stage::Roll));
    }
    // Benched: player 2 does not play, once.
    let mut g = set([team(&["Benched"]), team(&[])]);
    g.act(using(0, "Benched"), &mut never);
    // Without points for more.
    g.pawns[0][0].points = 0;
    for turn in [0, 1] {
        g.roll(1, &mut never);
        g.act(Action::Move(0), &mut never);
        assert_eq!((g.turn, g.stage), (turn, Stage::Roll));
    }
    // Time Out: nobody captures it, but its turn is over.
    let mut g = set([team(&["Time Out"]), team(&[])]);
    g.act(using(0, "Time Out"), &mut never);
    assert_eq!((g.turn, g.stage), (1, Stage::Roll));
    assert!(g.under(Kind::Shield, (0, 0)));
}

#[test]
fn a_roll_can_be_chosen_or_turned_against_a_foe() {
    let team = |kit| [(20, 14, false, kit), NOBODY, NOBODY, NOBODY];
    let mut g = set([team(&["Wildcard"]), team(&[])]);
    g.act(using(0, "Wildcard"), &mut never);
    // The fourth side.
    g.answer(3, &mut never);
    assert_eq!(g.roll, Some(4));
    // Confuse: the next move of the foe goes back.
    let mut g = set([team(&["Confuse"]), team(&[])]);
    g.act(using(0, "Confuse"), &mut never);
    g.roll(1, &mut never);
    g.act(Action::Move(0), &mut never);
    g.roll(2, &mut never);
    assert_eq!(g.destination(0), Some(18));
    g.act(Action::Move(0), &mut never);
    assert!(!g.under(Kind::Confused, (1, 0)));
}

#[test]
fn one_pawn_of_a_barrier_can_be_captured() {
    for (kit, captures) in [(&[][..], false), (&["Wedge"], true)] {
        let (mut g, to) = duel_ground(3, kit, &[], [&[], &[]]);
        g.pawns[1][1].progress = Some(across(to));
        g.roll(3, &mut never);
        assert_eq!(g.destination(0).is_some(), captures);
        if captures {
            g.act(Action::Move(0), &mut never);
            let left = g.on_cell(g.cell((0, 0)).unwrap());
            assert_eq!(left.len(), 2);
            // It gives no bonus.
            assert_eq!((g.turn, g.stage), (1, Stage::Roll));
        }
    }
}

#[test]
fn a_loaded_captor_can_build_the_key() {
    for (points, builds) in [(9, false), (10, true)] {
        let (mut g, _) = duel_ground(3, &["Trophy Key"], &[], [&[], &[]]);
        g.pawns[0][0].points = points;
        g.pawns[0][1].progress = Some(1);
        g.roll(3, &mut never);
        g.act(Action::Move(0), &mut never);
        assert_eq!(g.pawns[0][0].has_key, builds);
    }
}

#[test]
fn a_foe_at_the_gate_shuts_it() {
    let g = Match::new(board(2));
    let entry = g.board.entry_steps();
    for (kit, open) in [(&[][..], true), (&["Gatecrasher"], false)] {
        let g = set([
            [(entry - 2, 0, true, &[]), NOBODY, NOBODY, NOBODY],
            [(across(entry), 0, false, kit), NOBODY, NOBODY, NOBODY],
        ]);
        assert_eq!(g.gate_open((0, 0)), open);
    }
}

#[test]
fn a_captured_pawn_can_come_out_where_it_was() {
    let (mut g, to) = duel_ground(3, &[], &["Phantom"], [&[], &[]]);
    g.pawns[0][1].progress = Some(1);
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert!(g.at_home((1, 0)));
    // The captor leaves, and it is player 2's turn.
    g.act(Action::Move(0), &mut never);
    assert_eq!(g.turn, 1);
    g.roll(5, &mut never);
    // Which pawn, and then where.
    g.answer(0, &mut never);
    let cells: Vec<_> = g.asking().unwrap().choices.iter().map(|c| c.cell).collect();
    let lost = g.shift(g.start(0), to as i64);
    assert_eq!(cells, [Some(g.start(1)), Some(lost)]);
}

#[test]
fn an_ability_can_be_swapped_for_a_new_one() {
    let mut g = set([
        [(20, 14, false, &["Shapeshifter"]), NOBODY, NOBODY, NOBODY],
        [(20, 0, false, &[]), NOBODY, NOBODY, NOBODY],
    ]);
    g.act(using(0, "Shapeshifter"), &mut never);
    let ability = g.asking().unwrap().choices[2].ability.unwrap();
    g.answer(2, &mut never);
    assert_eq!(g.kit((0, 0)), [ability]);
}

#[test]
fn abilities_are_paid_with_points() {
    let one = |points, kit| {
        set([
            [(20, points, false, kit), NOBODY, NOBODY, NOBODY],
            [(20, 0, false, &[]), NOBODY, NOBODY, NOBODY],
        ])
    };
    // Teleporter: not with a point less than it costs.
    let price = one(0, &["Teleporter"]).price(ability("Teleporter"));
    assert!(!one(price - 1, &["Teleporter"])
        .extras()
        .contains(&using(0, "Teleporter")));
    let mut g = one(price + 2, &["Teleporter"]);
    g.act(using(0, "Teleporter"), &mut never);
    assert_eq!((g.points((0, 0)), g.on_track(0, 0)), (2, g.on_track(0, 0)));
    // Once per turn, even if it could pay again.
    g.pawns[0][0].points = 14;
    assert!(!g.extras().contains(&using(0, "Teleporter")));
    // Trapper is paid when it is placed, not when it works, and is only one.
    let mut g = one(14, &["Trapper"]);
    g.act(using(0, "Trapper"), &mut never);
    g.answer(0, &mut never);
    let left = g.points((0, 0));
    assert_eq!(left, 14 - g.price(ability("Trapper")));
    g.tell((0, 0), ability("Trapper"));
    assert_eq!(g.points((0, 0)), left);
    g.abilities.renew_all();
    g.pawns[0][0].points = 14;
    g.act(using(0, "Trapper"), &mut never);
    g.answer(1, &mut never);
    assert_eq!(g.tokens.len(), 1);
}

#[test]
fn an_extra_turn_cannot_buy_another() {
    let team = |kit| [(20, 14, false, kit), NOBODY, NOBODY, NOBODY];
    let mut g = set([team(&["Extra Time"]), team(&[])]);
    g.act(using(0, "Extra Time"), &mut never);
    g.roll(1, &mut never);
    g.act(Action::Move(0), &mut never);
    g.pawns[0][0].points = 14;
    assert_eq!((g.turn, g.stage), (0, Stage::Roll));
    assert!(!g.extras().contains(&using(0, "Extra Time")));
}

#[test]
fn what_was_bought_works_later() {
    let team = |kit| [(20, 14, false, kit), NOBODY, NOBODY, NOBODY];
    // Hex: the next 6 of the foe is a 1, though its pawn has no points left.
    let mut g = set([team(&["Hex"]), team(&[])]);
    g.act(using(0, "Hex"), &mut never);
    if g.asking().is_some() {
        g.answer(0, &mut never);
    }
    g.pawns[0][0].points = 0;
    g.roll(1, &mut never);
    g.act(Action::Move(0), &mut never);
    g.roll(6, &mut never);
    assert_eq!((g.turn, g.roll), (1, Some(1)));
    // Encore: the roll that banked also moves.
    let mut g = set([team(&["Encore"]), team(&[])]);
    g.pawns[0][0].lapped = false;
    g.pawns[0][0].points = 5;
    g.roll(3, &mut never);
    g.act(using(0, "Encore"), &mut never);
    g.act(Action::Bank(0), &mut never);
    // Moving is all that is left, so it is done at once.
    let pawn = g.pawn((0, 0));
    let paid = g.price(ability("Encore"));
    assert_eq!((pawn.progress, pawn.points), (Some(23), 5 - paid + 3));
    assert_eq!(g.turn, 1);
}

#[test]
fn a_team_can_be_sabotaged_once_for_each_key() {
    let team = |kit| [(20, 14, false, kit), NOBODY, NOBODY, NOBODY];
    let mut g = set([team(&["Sabotage"]), team(&[])]);
    let before = g.key_cost((1, 0));
    g.act(using(0, "Sabotage"), &mut never);
    if g.asking().is_some() {
        g.answer(0, &mut never);
    }
    assert_eq!(g.key_cost((1, 0)), before + 3);
    g.abilities.renew_all();
    g.pawns[0][0].points = 14;
    assert!(!g.extras().contains(&using(0, "Sabotage")));
}

#[test]
fn a_twin_key_is_dearer_and_never_a_third() {
    let mut g = set([
        [
            (20, 0, true, &[]),
            (30, 18, false, &["Twin Key"]),
            NOBODY,
            NOBODY,
        ],
        [NOBODY; PAWN_COUNT],
    ]);
    assert_eq!(g.key_cost((0, 1)), 19);
    g.roll(1, &mut never);
    g.act(Action::Bank(1), &mut never);
    assert!(g.has_key((0, 0)) && g.has_key((0, 1)));
    // Not another one after giving it away.
    g.move_key((0, 1), (0, 0));
    g.pawns[0][2] = g.pawns[0][1];
    g.pawns[0][2].has_key = true;
    assert!(!g.can_bank((0, 1)));
}

// The draft.

fn die_of(luck: &mut Luck) -> impl FnMut() -> u32 + '_ {
    || luck.die()
}

#[test]
fn every_team_picks_in_turn_and_never_the_same() {
    let mut luck = Luck::new(1);
    let mut g = Match::with_draft(board(3));
    let mut order = Vec::new();
    let mut plain = [
        "Reverse Gear",
        "Split Step",
        "Ferry",
        "Safe Hop",
        "Herder",
        "Rendezvous",
        "Magnet",
        "Relay Run",
        "Leapfrog",
        "Portal",
        "Sprinter",
        "Teleporter",
    ]
    .map(ability);
    for (i, &ability) in plain.iter().enumerate() {
        assert_eq!(g.stage, Stage::Draft);
        order.push(g.draft.player());
        let pawn = i / 3;
        if i > 0 {
            // Taken, by whoever it was.
            let before = g.draft.player();
            g.pick_ability(pawn, plain[i - 1], &mut die_of(&mut luck));
            assert_eq!(g.draft.player(), before);
            assert!(g.kit((before, pawn)).is_empty());
        }
        if i >= 3 {
            // A pawn with one already.
            g.pick_ability(pawn - 1, ability, &mut die_of(&mut luck));
            assert!(!g.draft.is_taken(ability));
        }
        g.pick_ability(pawn, ability, &mut die_of(&mut luck));
    }
    assert_eq!(order, [0, 1, 2].repeat(4));
    assert_eq!(g.stage, Stage::Roll);
    let mut kits = g.abilities.kits().concat().concat();
    kits.sort_unstable();
    plain.sort_unstable();
    assert_eq!(kits, plain);
}

#[test]
fn whole_drafts_with_any_ability_end_with_one_each() {
    let mut luck = Luck::new(2);
    let special = [
        "Double Pick",
        "Veto",
        "Garrison",
        "Starter Key",
        "Spare Pick",
        "Apprentice",
    ]
    .map(ability);
    for game in 0..400 {
        let mut die = Luck::new(game);
        let mut g = Match::with_draft(board_for(2 + game as u32 % 2, 1 + game as u32 / 2 % 8));
        let mut picks = 0;
        while g.stage == Stage::Draft {
            picks += 1;
            assert!(picks < 1000, "the draft does not end");
            let ability = if luck.below(3) == 0 {
                special[luck.below(special.len())]
            } else {
                any_ability(&mut luck)
            };
            if g.is_spare_pick() && luck.below(2) == 0 {
                g.skip_pick(&mut || die.die());
            } else {
                let pawn = luck.below(g.pawn_count());
                g.pick_ability(pawn, ability, &mut || die.die());
            }
        }
        for who in g.all_pawns() {
            assert!(!g.kit(who).is_empty() || g.asking().is_some());
        }
        let mut answers = 0;
        while let Some(ask) = g.asking() {
            answers += 1;
            assert!(answers < 100);
            let choice = luck.below(ask.choices.len());
            g.answer(choice, &mut || die.die());
        }
        assert_eq!(g.stage, Stage::Roll);
    }
}

#[test]
fn draft_abilities_change_the_order() {
    let mut luck = Luck::new(3);
    let mut pick =
        |g: &mut Match, pawn, name| g.pick_ability(pawn, ability(name), &mut || luck.die());
    // Two in a row.
    let mut g = Match::with_draft(board(2));
    pick(&mut g, 0, "Double Pick");
    assert_eq!(g.draft.player(), 0);
    pick(&mut g, 1, "Split Step");
    assert_eq!(g.draft.player(), 1);
    // A ban, then the other team.
    pick(&mut g, 0, "Veto");
    assert!(g.draft.is_banning());
    pick(&mut g, 0, "Reverse Gear");
    assert!(g.draft.is_taken(ability("Reverse Gear")) && !g.draft.is_banning());
    assert!(g
        .abilities
        .kits()
        .concat()
        .concat()
        .iter()
        .all(|ability| ability.name() != "Reverse Gear"));
    // A fifth one, to keep the best.
    let mut g = Match::with_draft(board(2));
    for (pawn, name) in [
        (0, "Spare Pick"),
        (0, "Reverse Gear"),
        (1, "Split Step"),
        (1, "Ferry"),
        (2, "Safe Hop"),
        (2, "Herder"),
        (3, "Rendezvous"),
        (3, "Magnet"),
    ] {
        pick(&mut g, pawn, name);
    }
    assert!(g.is_spare_pick());
    pick(&mut g, 2, "Relay Run");
    assert_eq!(
        (g.kit((0, 2)), g.stage),
        (&[ability("Relay Run")][..], Stage::Roll)
    );
}

#[test]
fn the_comparison_sees_no_difference_where_there_is_none() {
    assert!(!matters(ability("Spare Pick"), 1500));
    assert!(!matters(ability("Double Pick"), 1500));
}

/// A game where each ability that seldom matters does, so as not to look for it.
/// `FIND=<file> cargo test find_games -- --ignored` writes them again.
const FOUND: &[(&str, usize)] = &include!("found.in");

const TRIALS: usize = 200;

fn all_matter(shard: usize, shards: usize) {
    let abilities = catalog::all().skip(shard).step_by(shards);
    let mut dead = Vec::new();
    for ability in abilities.filter(|ability| !ELSEWHERE.contains(&ability.name())) {
        let found = FOUND.iter().filter(|f| f.0 == ability.name()).map(|f| f.1);
        // The rules can have changed since they were found.
        if matters_in(ability, found.chain(0..10 * TRIALS)).is_none() {
            dead.push(ability);
        }
    }
    assert!(dead.is_empty(), "these change nothing: {dead:?}");
}

#[test]
#[ignore = "looks for the games of `FOUND`, which takes minutes"]
fn find_games() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..7 {
            s.spawn(|| loop {
                let next = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(ability) = catalog::all().nth(next) else {
                    break;
                };
                if ELSEWHERE.contains(&ability.name()) {
                    continue;
                }
                match matters_in(ability, 0..4_000) {
                    Some(trial) if trial < TRIALS => {}
                    Some(trial) => {
                        println!("({ability:?}, {trial})");
                        found.lock().unwrap().push((ability.name(), trial))
                    }
                    None => println!("{ability:?} changes nothing"),
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap();
    found.sort_unstable();
    let text: Vec<String> = found.iter().map(|f| format!("{f:?}")).collect();
    std::fs::write(
        std::env::var("FIND").unwrap(),
        format!("[{}]\n", text.join(", ")),
    )
    .unwrap();
}

macro_rules! matter {
    ($($name:ident $n:expr;)*) => {$(
        #[test]
        fn $name() {
            all_matter($n, 8);
        }
    )*};
}

matter! {
    every_ability_changes_the_game_0 0;
    every_ability_changes_the_game_1 1;
    every_ability_changes_the_game_2 2;
    every_ability_changes_the_game_3 3;
    every_ability_changes_the_game_4 4;
    every_ability_changes_the_game_5 5;
    every_ability_changes_the_game_6 6;
    every_ability_changes_the_game_7 7;
}

#[test]
fn teams_of_any_size_can_have_any_ability() {
    for pawns in [1, 2, 3, 5, 8] {
        for seed in 0..60 {
            let mut g = Match::new(board_for(3, pawns));
            let mut luck = Luck::new(seed);
            for who in g.all_pawns().collect::<Vec<_>>() {
                let ability = any_ability(&mut luck);
                g.abilities.set_kit(who, vec![ability]);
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
