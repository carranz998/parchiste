use super::super::catalog;
use super::*;
use crate::config::BoardConfig;

fn on(teams: u32, pawns: u32, squares: u32) -> Match {
    let config = BoardConfig {
        player_count: teams,
        pawn_count: pawns,
        track_length: squares,
        safe_gap_pattern: [7, 5, 5].repeat(squares as usize / 17),
        ..BoardConfig::default()
    };
    Match::new(Board::build(&config).unwrap())
}

fn ability(name: &str) -> AbilityRef {
    AbilityRef::find(name).unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn the_key_costs_more_on_longer_matches() {
    for (teams, pawns, squares, key) in [
        (2, 4, 17, 15),
        (6, 4, 17, 15),
        (6, 6, 17, 20),
        (4, 4, 34, 20),
        (6, 4, 51, 50),
        (6, 6, 51, 60),
        (6, 8, 51, 70),
    ] {
        let g = on(teams, pawns, squares);
        assert_eq!(g.key_points(), key, "{teams} {pawns} {squares}");
    }
}

#[test]
fn everything_can_be_bought_and_is_cheaper_than_the_key() {
    for g in [on(2, 1, 17), on(6, 4, 17), on(6, 6, 51), on(15, 8, 51)] {
        for ability in catalog::all().filter(|ability| ability.price.is_some()) {
            let (name, price) = (ability.name, g.price(ability));
            assert!((3..g.key_points()).contains(&price), "{name}: {price}");
        }
        // It never pays to give points to oneself.
        assert!(g.gift() < g.price(ability("Care Package")));
    }
}

#[test]
fn texts_have_the_numbers_of_the_board() {
    for g in [on(6, 4, 17), on(6, 6, 51)] {
        for n in catalog::all() {
            let text = g.effect_text(n) + &g.nerf_text(n);
            assert!(!text.contains(['{', '}']), "{text}");
        }
    }
    let g = on(6, 6, 51);
    let rocket = ability("Rocket");
    assert!(g.effect_text(rocket).contains("60 cells"));
    assert!(g
        .nerf_text(rocket)
        .starts_with("Costs 30 points. Once per turn"));
    assert!(g.effect_text(ability("Altar")).contains("48 points"));
}

/// `cargo test print_prices -- --ignored --nocapture`.
#[test]
#[ignore = "only shows the prices"]
fn print_prices() {
    let boards = [on(6, 4, 17), on(6, 6, 17), on(4, 4, 34), on(6, 6, 51)];
    let row = |name: &str, n: &dyn Fn(&Match) -> u32| {
        let cells: Vec<String> = boards.iter().map(|g| n(g).to_string()).collect();
        println!("{name} | {}", cells.join(" | "));
    };
    row("The key", &Match::key_points);
    for n in catalog::all() {
        if boards[0].cost_to_use(n) > 0 {
            row(n.name(), &|g| g.cost_to_use(n));
        }
    }
}
