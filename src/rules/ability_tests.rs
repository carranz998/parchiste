//! Random games with every ability, and tests of some of them.

use super::*;
use crate::config::BoardConfig;

/// A fixed sequence (xorshift), so a failure repeats.
pub(super) struct Luck(u64);

impl Luck {
    pub(super) fn new(seed: u64) -> Self {
        Self(0x9e37_79b9_7f4a_7c15 ^ (seed.wrapping_add(1)).wrapping_mul(0xd134_2543_de82_ef95))
    }

    pub(super) fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 33) as usize % n
    }

    pub(super) fn die(&mut self) -> u32 {
        self.below(6) as u32 + 1
    }
}

pub(super) fn board(players: usize) -> Board {
    board_for(players as u32, PAWN_COUNT as u32)
}

/// A board for teams of `pawns`.
pub(super) fn board_for(players: u32, pawns: u32) -> Board {
    let config = BoardConfig {
        player_count: players,
        pawn_count: pawns,
        ..BoardConfig::default()
    };
    Board::build(&config).unwrap()
}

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
                g.pawns[who.0][who.1].points = luck.below(KEY_POINTS as usize) as u32;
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
        let kits = || format!("{what}: {who:?} {:?}", g.kits);
        assert!(
            !(p.has_key || p.points > 0)
                || g.cell(who).is_some()
                || p.progress.is_none()
                || g.holds(who, 731),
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
            let most = if there.iter().any(|&p| g.kit(p).contains(&299))
                || g.known[4] >> (299 - 256) & 1 == 1
            {
                SQUARE_CAPACITY + 1
            } else {
                SQUARE_CAPACITY
            };
            assert!(there.len() <= most, "{} {there:?}", kits());
        }
    }
    for team in &g.pawns {
        let keys = team.iter().filter(|p| p.has_key).count();
        let two = g.known.iter().any(|&k| k != 0);
        assert!(
            keys <= 1 + usize::from(two),
            "{what}: {keys} keys {:?}",
            g.kits
        );
    }
}

/// Does one thing at random. false if the game is over.
pub(super) fn step(g: &mut Match, luck: &mut Luck, die: &mut Luck) -> bool {
    let mut roll = || die.die();
    if let Some(ask) = g.asking() {
        assert!(!ask.choices.is_empty());
        let choice = luck.below(ask.choices.len().min(60));
        g.answer(choice, &mut roll);
        return true;
    }
    let extras = g.extras();
    match g.stage {
        Stage::Over => return false,
        Stage::Draft => unreachable!(),
        Stage::Roll if extras.is_empty() || luck.below(3) > 0 => {
            let value = roll();
            g.roll(value, &mut roll);
        }
        _ => {
            let mut choices = g.options();
            choices.extend(extras);
            if g.can_continue() {
                choices.push(Action::Continue);
            }
            assert!(
                !choices.is_empty(),
                "nothing to do {:?} {:?}",
                g.stage,
                g.kits
            );
            g.act(choices[luck.below(choices.len())], &mut roll);
        }
    }
    true
}

/// Plays a game, and returns the abilities that did something.
fn run(mut g: Match, seed: u64, anywhere: bool, actions: usize) -> BTreeSet<u16> {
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
fn play(shard: u64, games: usize, actions: usize) -> BTreeSet<u16> {
    let mut luck = Luck::new(shard);
    let mut fired = BTreeSet::new();
    let boards = [board(2), board(3)];
    let mut deck: Vec<u16> = Vec::new();
    let mut failed = 0;
    for game in 0..games {
        let players = 2 + usize::from(game % 4 == 3);
        let mut g = Match::new(boards[players - 2].clone());
        for who in g.all_pawns().collect::<Vec<_>>() {
            if deck.is_empty() {
                deck = (1..=catalog::COUNT as u16).collect();
                for i in (1..deck.len()).rev() {
                    deck.swap(i, luck.below(i + 1));
                }
            }
            let id = deck.pop().unwrap();
            g.set_kit(who, vec![id]);
            g.draft.forbid(id);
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
                let text: Vec<String> = fired.iter().map(u16::to_string).collect();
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
            let pawn = &mut g.pawns[who.0][who.1];
            if key && i == 0 {
                pawn.has_key = true;
            } else if luck.below(3) > 0 {
                pawn.points = luck.below(KEY_POINTS as usize) as u32;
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
}

/// What can be told apart from outside.
fn look(g: &Match) -> String {
    let ask = g.asking().map(|a| (a.player, a.choices.len()));
    let tokens: Vec<_> = g.tokens.iter().map(|t| (t.cell, t.ability)).collect();
    let bonus = (
        &g.bonuses.len(),
        &g.extra,
        g.encore,
        &g.skips,
        &g.next_cost,
        &g.surcharge,
    );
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

/// Plays the same with an ability and without it, until something differs.
fn matters_in(id: u16, trials: impl Iterator<Item = usize>) -> Option<usize> {
    let boards = [board(2), board(3)];
    for trial in trials {
        let mut luck = Luck::new(u64::from(id) << 32 | trial as u64);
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
            without.bonus = Some(bonus);
            without.stage = Stage::Spend {
                value: bonus.n,
                bonus: true,
            };
        }
        // Half of the times the others have abilities too.
        if trial % 2 == 1 {
            for who in without.all_pawns().collect::<Vec<_>>() {
                if who != owner {
                    let other = luck.below(catalog::COUNT) as u16 + 1;
                    without.set_kit(who, vec![other]);
                }
            }
        }
        let mut with = without.clone();
        with.set_kit(owner, vec![id]);
        // One that does nothing on the board.
        without.set_kit(owner, vec![996]);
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

fn matters(id: u16, trials: usize) -> bool {
    matters_in(id, 0..trials).is_some()
}

/// Those that only work before the match, or only show something.
const ELSEWHERE: &[u16] = &[
    953, 954, 955, 956, 957, 958, 959, 962, 964, 965, 966, 967, 969, 970, 972, 973, 976, 986, 991,
    996, 140, 214,
];

// Some abilities that random games seldom reach.

/// Two players: each pawn as (steps from its start, points, key) with its
/// abilities. Player 1 has to move.
type Setup<'a> = [(usize, u32, bool, &'a [u16]); PAWN_COUNT];
const HOME: usize = usize::MAX;
const NOBODY: (usize, u32, bool, &[u16]) = (HOME, 0, false, &[]);

fn set(teams: [Setup; 2]) -> Match {
    let mut g = Match::new(board(2));
    for (team, pawns) in teams.iter().enumerate() {
        for (i, &(at, points, has_key, kit)) in pawns.iter().enumerate() {
            g.pawns[team][i] = Pawn {
                progress: (at != HOME).then_some(at),
                points,
                has_key,
            };
            g.set_kit((team, i), kit.to_vec());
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
fn duel_ground(steps: usize, ours: &[u16], theirs: &[u16], more: [&[u16]; 2]) -> (Match, usize) {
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

#[test]
fn relentless_captures_what_abilities_protect() {
    // A rookie cannot be captured in the first rounds.
    for relentless in [false, true] {
        let kit: &[u16] = if relentless { &[998] } else { &[] };
        let (mut g, _) = duel_ground(3, kit, &[961], [&[], &[]]);
        g.turns.fill(1);
        g.roll(3, &mut never);
        g.act(Action::Move(0), &mut never);
        assert_eq!(g.pawns[1][0].progress.is_none(), relentless);
    }
    // And nothing undoes it.
    let (mut g, _) = duel_ground(3, &[998], &[265], [&[], &[]]);
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert_eq!(g.pawns[1][0].progress, None);
}

#[test]
fn tough_stays_where_it_is_captured_once() {
    let (mut g, to) = duel_ground(3, &[], &[265], [&[], &[]]);
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    let pawn = g.pawns[1][0];
    assert_eq!((pawn.progress, pawn.points), (Some(across(to)), 0));
    assert!(!g.own((1, 0), 265));
}

#[test]
fn bonus_moves_do_not_capture_some_pawns() {
    for (theirs, more, points, safe) in [
        (&[][..], &[][..], 5, false),
        (&[258], &[], 5, true),
        (&[819], &[], 13, true),
        (&[819], &[], 12, false),
        (&[], &[917], 5, true),
    ] {
        let at = plain_stretch(&Match::new(board(2)));
        // Twenty steps behind it, with a bonus of 20.
        let mut g = set([
            [(at + 2, 0, false, &[]), NOBODY, NOBODY, NOBODY],
            [
                (across(at + 22), points, false, theirs),
                (across(at + 24), 0, false, more),
                NOBODY,
                NOBODY,
            ],
        ]);
        assert!(!g.on_safe((1, 0)));
        g.stage = Stage::Spend {
            value: 20,
            bonus: true,
        };
        g.roll = Some(3);
        g.act(Action::Move(0), &mut never);
        assert_eq!(
            g.pawns[1][0].progress.is_some(),
            safe,
            "{theirs:?} {more:?}"
        );
    }
}

#[test]
fn a_captured_last_pawn_goes_to_its_start() {
    let trip = board(2).trip_length();
    let (mut g, _) = duel_ground(3, &[], &[275], [&[], &[]]);
    for pawn in &mut g.pawns[1][1..] {
        pawn.progress = Some(trip);
    }
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert_eq!(g.pawns[1][0].progress, Some(0));
}

#[test]
fn long_memory_captures_its_captor_on_a_safe_square() {
    let (mut g, _) = duel_ground(3, &[], &[246], [&[], &[]]);
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    let safe = g.next_safe(g.cell((0, 0)).unwrap(), 1).unwrap();
    assert_eq!(g.is_open((0, 0), (1, 0), safe), Some(0));
    assert_eq!(g.is_open((0, 0), (1, 1), safe), None);
}

#[test]
fn one_pawn_of_a_barrier_can_be_captured_with_wedge() {
    for wedge in [false, true] {
        let kit: &[u16] = if wedge { &[317] } else { &[] };
        let (mut g, to) = duel_ground(3, kit, &[], [&[], &[]]);
        g.pawns[1][1].progress = g.pawns[1][0].progress;
        g.roll(3, &mut never);
        let action = Action::Step {
            pawn: 0,
            ability: 317,
            to,
        };
        assert_eq!(g.options().contains(&action), wedge);
        if wedge {
            g.act(action, &mut never);
            let left = g.pawns[1].iter().filter(|p| p.progress.is_some()).count();
            assert_eq!((left, g.pawns[0][0].progress), (1, Some(to)));
            // It earns nothing.
            assert!(!matches!(g.stage, Stage::Spend { bonus: true, .. }));
        }
    }
}

#[test]
fn guardian_keeps_its_ally_from_losing_points() {
    for guardian in [false, true] {
        let kit: &[u16] = if guardian { &[828] } else { &[] };
        let (mut g, _) = duel_ground(3, &[], &[], [&[], kit]);
        g.pawns[1][1].progress = g.pawns[1][0].progress;
        g.log.clear();
        let lost = g.lose(((0, 0), 102), (1, 0), 3).ok().unwrap();
        assert_eq!(lost, if guardian { 0 } else { 3 });
    }
}

#[test]
fn the_bank_after_homecoming_bank_counts_double_even_in_another_turn() {
    let trip = board(2).trip_length();
    let mut g = set([
        [
            (trip - 2, 0, false, &[721]),
            (20, 0, false, &[]),
            NOBODY,
            NOBODY,
        ],
        [(20, 0, false, &[]), NOBODY, NOBODY, NOBODY],
    ]);
    g.roll(2, &mut never);
    g.act(Action::Move(0), &mut never);
    assert_eq!(g.pawns[0][0].progress, Some(trip));
    while g.turn == 0 {
        // The bonus, and what comes after it.
        let next = *g.options().first().unwrap_or(&Action::Continue);
        g.act(next, &mut never);
    }
    g.turn = 0;
    g.stage = Stage::Roll;
    for (value, points) in [(3, 6), (4, 10)] {
        g.roll(value, &mut never);
        g.act(Action::Bank(1), &mut never);
        assert_eq!(g.pawns[0][1].points, points);
        g.turn = 0;
        g.stage = Stage::Roll;
    }
}

#[test]
fn partners_are_picked_at_the_start() {
    let mut g = set([
        [(20, 0, false, &[915]), (30, 0, false, &[]), NOBODY, NOBODY],
        [NOBODY; PAWN_COUNT],
    ]);
    g.go(Todo::Start, &mut never);
    let ask = g.asking().expect("which ally");
    assert_eq!(ask.choices.len(), 3);
    g.answer(0, &mut never);
    g.roll(3, &mut never);
    g.act(Action::Move(1), &mut never);
    // The other can follow one square.
    assert!(g.asking().is_some());
    g.answer(0, &mut never);
    assert_eq!(g.pawns[0][0].progress, Some(21));
}

/// Dice that fall as told.
fn dice(values: &[u32]) -> impl FnMut() -> u32 + '_ {
    let mut values = values.iter();
    move || *values.next().expect("one more die than expected")
}

/// Player 1's carrier is four squares behind an ally, with a foe halfway.
fn pass_ground(from: &[u16], to: &[u16], foe: &[u16], foe_mate: &[u16]) -> Match {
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
    let trip = board(2).trip_length();
    // Who has what, the dice, and whether the pass gets there.
    type Kit<'a> = &'a [u16];
    type Case<'a> = (Kit<'a>, Kit<'a>, Kit<'a>, Kit<'a>, &'a [u32], bool);
    let cases: [Case; 11] = [
        // Ties.
        (&[553], &[], &[], &[], &[3, 3], true),
        (&[], &[833], &[], &[], &[3, 3], false),
        // The foe's bonuses, and none with Pinpoint.
        (&[], &[], &[596], &[], &[4, 3], false),
        (&[586], &[], &[596], &[], &[4, 3], true),
        (&[], &[], &[895], &[], &[4, 3], true),
        // No duel at all.
        (&[556], &[], &[], &[], &[], true),
        // Low rolls count as 3.
        (&[588], &[], &[], &[], &[1, 2], true),
        (&[], &[], &[588], &[], &[3, 1], false),
        // Two dice, the better one.
        (&[555], &[], &[], &[], &[1, 5, 4], true),
        // The roll is the die.
        (&[558], &[], &[], &[], &[3], true),
        // A tie is rolled again.
        (&[592], &[], &[], &[], &[3, 3, 5, 2], true),
    ];
    for (from, to, foe, mate, rolls, wins) in cases {
        let mut g = pass_ground(from, to, foe, mate);
        assert_eq!(passes(&mut g, rolls), wins, "{from:?} {to:?} {foe:?}");
    }
    // A pawn at the goal wins the foe's ties, even against this.
    let mut g = pass_ground(&[553], &[], &[], &[723]);
    g.pawns[1][1].progress = Some(trip);
    assert!(!passes(&mut g, &[3, 3]));
    // Partners win ties between them.
    let mut g = pass_ground(&[594], &[], &[], &[]);
    let partner = g.code((0, 1));
    g.set((0, 0), 594, partner);
    assert!(passes(&mut g, &[3, 3]));
}

#[test]
fn an_interception_can_give_the_foe_more() {
    // That team cannot pass in its next turn.
    let mut g = pass_ground(&[], &[], &[605], &[]);
    assert!(!passes(&mut g, &[1, 6]));
    g.pawns[0][0].has_key = true;
    g.turn = 0;
    g.turns[0] += 1;
    g.stage = Stage::Roll;
    g.roll(4, &mut never);
    assert!(!g.options().contains(&Action::Pass(1)));
    // One more in the next duels, until its turn.
    let mut g = pass_ground(&[], &[], &[618], &[]);
    assert!(!passes(&mut g, &[1, 6]));
    let more = g
        .effects
        .iter()
        .any(|e| e.kind == Kind::Strong && e.who == (1, 0));
    assert!(more || g.turn == 1);
    // The thrower goes home too.
    let mut g = pass_ground(&[], &[], &[630], &[]);
    g.act(Action::Pass(1), &mut dice(&[1, 6]));
    assert_eq!(g.asking().map(|a| a.player), Some(1));
    g.answer(0, &mut never);
    assert_eq!(g.pawns[0][0].progress, None);
}

#[test]
fn sanctuary_and_gate_watch_protect() {
    let mut g = set([
        [(1, 0, true, &[]), (20, 0, false, &[286]), NOBODY, NOBODY],
        [(1, 0, false, &[]), NOBODY, NOBODY, NOBODY],
    ]);
    let safe = (4..g.ring())
        .find(|&n| g.is_safe(g.shift(g.start(0), n as i64)))
        .unwrap();
    g.pawns[0][1].progress = Some(safe);
    g.pawns[0][0].progress = Some(safe - 3);
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert!(g.under(Kind::Shield, (0, 0)));

    let (entry, gate) = (board(2).entry_steps(), Match::new(board(2)).gate(0));
    for watch in [false, true] {
        let kit: &[u16] = if watch { &[733] } else { &[] };
        // An Infiltrator, which captures on safe squares.
        let behind = |g: &Match| g.dist(g.start(1), g.shift(gate, -3));
        let g = Match::new(board(2));
        let mut g = set([
            [
                (entry, 4, false, &[]),
                (entry + 2, 0, false, kit),
                NOBODY,
                NOBODY,
            ],
            [(behind(&g), 0, false, &[296]), NOBODY, NOBODY, NOBODY],
        ]);
        g.turn = 1;
        g.roll(3, &mut never);
        g.act(Action::Move(0), &mut never);
        assert_eq!(g.pawns[0][0].progress.is_some(), watch);
    }
}

#[test]
fn a_barrier_protects_the_pawn_behind_it() {
    for (behind, wall, safe) in [
        (&[][..], &[][..], false),
        (&[888], &[], true),
        (&[], &[335], true),
    ] {
        let (mut g, to) = duel_ground(3, &[], behind, [&[], wall]);
        let ahead = Some(across(to) + 1);
        g.pawns[1][1].progress = ahead;
        g.pawns[1][2].progress = ahead;
        g.roll(3, &mut never);
        g.act(Action::Move(0), &mut never);
        assert_eq!(g.pawns[1][0].progress.is_some(), safe);
    }
}

#[test]
fn rich_escort_protects_the_carrier_on_its_square() {
    // With points or without them, against a loaded foe or not.
    for (kit, points, loaded, safe) in [
        (&[][..], 5, false, false),
        (&[750], 5, false, true),
        (&[750], 0, false, false),
        (&[750], 5, true, false),
    ] {
        let (mut g, to) = duel_ground(3, &[], &[], [&[], kit]);
        g.pawns[1][0] = Pawn {
            progress: Some(across(to)),
            points: 0,
            has_key: true,
        };
        g.pawns[1][1].progress = Some(across(to));
        g.pawns[1][1].points = points;
        g.pawns[0][0].points = u32::from(loaded);
        g.roll(3, &mut never);
        assert_eq!(g.options().contains(&Action::Move(0)), !safe);
    }
}

#[test]
fn some_banks_give_more() {
    // Mint: the ally on its square gets the roll that made the key.
    for (roll, ally) in [(3, 3), (4, 0)] {
        let mut g = set([
            [(1, 12, false, &[387]), (1, 0, false, &[]), NOBODY, NOBODY],
            [NOBODY; PAWN_COUNT],
        ]);
        g.roll(roll, &mut never);
        g.act(Action::Bank(0), &mut never);
        assert!(g.pawns[0][0].has_key);
        assert_eq!(g.pawns[0][1].points, ally);
    }
    // Near Miss: 13 points, then the next roll of this turn is worth two.
    for (same_turn, points) in [(true, None), (false, Some(14))] {
        let mut g = set([
            [(1, 7, false, &[821]), (20, 0, false, &[]), NOBODY, NOBODY],
            [(20, 0, false, &[]), NOBODY, NOBODY, NOBODY],
        ]);
        g.roll(6, &mut never);
        g.act(Action::Bank(0), &mut never);
        assert_eq!((g.pawns[0][0].points, g.stage), (13, Stage::Roll));
        if !same_turn {
            g.begin().ok().unwrap();
        }
        g.roll(1, &mut never);
        g.act(Action::Bank(0), &mut never);
        assert_eq!(g.pawns[0][0].has_key, points.is_none());
        assert_eq!(g.pawns[0][0].points, points.unwrap_or(0));
    }
    // Windfall Bank: the first bank after an interception.
    let mut g = pass_ground(&[], &[], &[620], &[]);
    assert!(!passes(&mut g, &[1, 6]));
    g.turn = 1;
    g.stage = Stage::Roll;
    g.roll(2, &mut never);
    g.act(Action::Bank(0), &mut never);
    assert_eq!(g.pawns[1][0].points, 4);
}

#[test]
fn points_can_be_guarded_or_avenged() {
    for (id, lost, back) in [(0, 3, 0), (755, 0, 0), (815, 3, 2)] {
        let kit: &[u16] = if id == 0 { &[] } else { &[id] };
        let (mut g, _) = duel_ground(3, &[], kit, [&[], &[]]);
        let at = g.pawns[0][0].progress.unwrap();
        assert_eq!(g.lose(((0, 0), 102), (1, 0), 3).ok(), Some(lost));
        assert_eq!(g.pawns[1][0].points, 5 - lost);
        assert_eq!(g.pawns[0][0].progress, Some(at - back));
    }
}

#[test]
fn anchor_keeps_its_ally_where_it_is() {
    for anchor in [false, true] {
        let kit: &[u16] = if anchor { &[1001] } else { &[] };
        let (mut g, to) = duel_ground(3, &[], &[], [&[], kit]);
        g.pawns[1][1].progress = g.pawns[1][0].progress;
        g.hop(((0, 0), 48), (1, 0), -1, false).ok();
        assert_eq!(g.pawns[1][0].progress == Some(across(to)), anchor);
    }
}

#[test]
fn ransom_saves_the_carrier_for_four_points() {
    let (mut g, to) = duel_ground(3, &[], &[], [&[], &[768]]);
    g.pawns[1][0] = Pawn {
        progress: Some(across(to)),
        points: 0,
        has_key: true,
    };
    g.pawns[1][1] = Pawn {
        progress: Some(across(to)),
        points: 6,
        has_key: false,
    };
    g.roll(3, &mut never);
    g.act(Action::Move(0), &mut never);
    assert_eq!(g.asking().map(|a| a.player), Some(1));
    g.answer(0, &mut never);
    assert!(g.pawns[1][0].has_key);
    assert_eq!(g.pawns[1][1].points, 2);
    assert_eq!(g.pawns[0][0].progress, Some(to - 1));
}

#[test]
fn passes_far_from_home_and_after_a_goal() {
    let trip = board(2).trip_length();
    // Recluse: with its passer more than six squares away, it wins ties.
    let mut g = set([
        [(12, 0, true, &[]), (20, 0, false, &[833]), NOBODY, NOBODY],
        [(across(15), 0, false, &[]), NOBODY, NOBODY, NOBODY],
    ]);
    g.roll(8, &mut never);
    assert!(passes(&mut g, &[3, 3]));
    // Holdout: one more, once a foe team has three pawns home.
    let mut g = pass_ground(&[930], &[], &[], &[]);
    for pawn in &mut g.pawns[1][1..] {
        pawn.progress = Some(trip);
    }
    assert!(passes(&mut g, &[3, 3]));
    // Clear Path: a pawn got home this turn, so nobody duels the pass.
    let mut g = pass_ground(&[], &[], &[], &[]);
    g.stage = Stage::Roll;
    g.pawns[0][2].progress = Some(trip - 6);
    g.set_kit((0, 2), vec![717]);
    g.roll(6, &mut never);
    g.act(Action::Move(2), &mut never);
    // The bonus goes to the ally out of the way.
    g.pawns[0][3].progress = Some(1);
    g.act(Action::Move(3), &mut never);
    g.pawns[0][3].progress = None;
    assert_eq!(g.stage, Stage::Roll);
    g.roll(4, &mut never);
    assert!(passes(&mut g, &[]));
}

#[test]
fn security_shuts_the_gate_to_those_without_a_key() {
    let (entry, gate) = (board(2).entry_steps(), Match::new(board(2)).gate(0));
    for guard in [false, true] {
        let kit: &[u16] = if guard { &[679] } else { &[] };
        let g = Match::new(board(2));
        let near = g.dist(g.start(1), g.shift(gate, 3));
        let mut g = set([
            [(entry - 1, 12, false, &[637]), NOBODY, NOBODY, NOBODY],
            [(near, 0, false, kit), NOBODY, NOBODY, NOBODY],
        ]);
        g.roll(3, &mut never);
        let enter = Action::Step {
            pawn: 0,
            ability: 637,
            to: entry + 2,
        };
        assert_eq!(g.options().contains(&enter), !guard);
    }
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
    let plain = [40, 41, 43, 44, 45, 46, 49, 50, 52, 54, 56, 57];
    for (i, &id) in plain.iter().enumerate() {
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
            g.pick_ability(pawn - 1, id, &mut die_of(&mut luck));
            assert!(!g.draft.is_taken(id));
        }
        g.pick_ability(pawn, id, &mut die_of(&mut luck));
    }
    assert_eq!(order, [0, 1, 2].repeat(4));
    assert_eq!(g.stage, Stage::Roll);
    let mut kits = g.kits.concat().concat();
    kits.sort_unstable();
    assert_eq!(kits, plain);
}

#[test]
fn whole_drafts_with_any_ability_end_with_one_each() {
    let mut luck = Luck::new(2);
    let special = [
        953, 955, 956, 957, 958, 962, 964, 965, 967, 969, 970, 971, 972, 973, 976, 986, 991,
    ];
    for game in 0..400 {
        let mut die = Luck::new(game);
        let mut g = Match::with_draft(board_for(2 + game as u32 % 2, 1 + game as u32 / 2 % 8));
        let mut picks = 0;
        while g.stage == Stage::Draft {
            picks += 1;
            assert!(picks < 1000, "the draft does not end");
            let id = if luck.below(3) == 0 {
                special[luck.below(special.len())]
            } else {
                luck.below(catalog::COUNT) as u16 + 1
            };
            if g.is_spare_pick() && luck.below(2) == 0 {
                g.skip_pick(&mut || die.die());
            } else {
                let pawn = luck.below(g.pawn_count());
                g.pick_ability(pawn, id, &mut || die.die());
            }
        }
        for who in g.all_pawns() {
            assert!(!g.kit(who).is_empty() || g.asking().is_some() || !g.any(986).is_empty());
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
    let mut pick = |g: &mut Match, pawn, id| g.pick_ability(pawn, id, &mut || luck.die());
    // Two in a row.
    let mut g = Match::with_draft(board(2));
    pick(&mut g, 0, 957);
    assert_eq!(g.draft.player(), 0);
    pick(&mut g, 1, 40);
    assert_eq!(g.draft.player(), 1);
    // A ban, then the other team.
    pick(&mut g, 0, 958);
    assert!(g.draft.is_banning());
    pick(&mut g, 0, 41);
    assert!(g.draft.is_taken(41) && !g.draft.is_banning());
    assert!(g.kits.concat().concat().iter().all(|&id| id != 41));
    // The last pick after all the others.
    let mut g = Match::with_draft(board(2));
    for (pawn, id) in [(0, 969), (0, 40), (1, 41), (1, 43), (2, 44), (2, 45)] {
        pick(&mut g, pawn, id);
    }
    assert_eq!(g.draft.player(), 1);
    // A fifth one, to keep the best.
    let mut g = Match::with_draft(board(2));
    for (pawn, id) in [
        (0, 973),
        (0, 40),
        (1, 41),
        (1, 43),
        (2, 44),
        (2, 45),
        (3, 46),
        (3, 49),
    ] {
        pick(&mut g, pawn, id);
    }
    assert!(g.is_spare_pick());
    pick(&mut g, 2, 50);
    assert_eq!((g.kit((0, 2)), g.stage), (&[50][..], Stage::Roll));
}

#[test]
fn the_comparison_sees_no_difference_where_there_is_none() {
    assert!(!matters(973, 1500));
    assert!(!matters(957, 1500));
}

/// Those with a test of their own, as few games get to them.
const RARE: &[u16] = &[
    335, 387, 620, 679, 717, 755, 768, 815, 821, 833, 888, 930, 1001, 286, 586, 594, 605, 618, 723,
    733, 246, 258, 275, 317, 819, 828, 915, 917, 998, 721, 750,
];

/// A game where each ability that seldom matters does, so as not to look for it.
/// `FIND=<file> cargo test find_games -- --ignored` writes them again.
const FOUND: &[(u16, usize)] = &include!("found.in");

const TRIALS: usize = 200;

fn all_matter(shard: usize, shards: usize) {
    let ids = (1..=catalog::COUNT as u16).filter(|&id| usize::from(id) % shards == shard);
    let mut dead = Vec::new();
    for id in ids.filter(|id| !ELSEWHERE.contains(id) && !RARE.contains(id)) {
        let found = FOUND.iter().filter(|f| f.0 == id).map(|f| f.1);
        // The rules can have changed since they were found.
        if matters_in(id, found.chain(0..10 * TRIALS)).is_none() {
            dead.push(id);
        }
    }
    assert!(dead.is_empty(), "these change nothing: {dead:?}");
}

#[test]
#[ignore = "looks for the games of `FOUND`, which takes minutes"]
fn find_games() {
    let next = std::sync::atomic::AtomicUsize::new(1);
    let found = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..7 {
            s.spawn(|| loop {
                let id = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed) as u16;
                if usize::from(id) > catalog::COUNT {
                    break;
                }
                if ELSEWHERE.contains(&id) || RARE.contains(&id) {
                    continue;
                }
                match matters_in(id, 0..4_000) {
                    Some(trial) if trial < TRIALS => {}
                    Some(trial) => {
                        println!("({id}, {trial})");
                        found.lock().unwrap().push((id, trial))
                    }
                    None => println!("{id} changes nothing"),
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
