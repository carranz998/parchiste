//! What the key and the strongest abilities cost, in points.
//!
//! The key costs more on a board with longer trips and more pawns, because the
//! match is longer and more points can be banked in it. What is bought with
//! points then costs a part of it, unless what it gives is worth the same on any
//! board, as a roll is.

use crate::board::Board;

use super::catalog;
use super::Match;

/// The least the key costs, for the smallest boards.
pub const LEAST_KEY: u32 = 15;
/// The higher, the cheaper the key: about a tenth more rolls in a match of six
/// teams with six pawns and 51 squares each.
const KEY_DIVISOR: f64 = 13.0;
/// The key costs a multiple of this.
const KEY_STEP: f64 = 5.0;
/// The squares of the track the distances of the abilities are meant for.
const USUAL_RING: usize = 102;
/// The least an ability that costs a part of the key does.
const LEAST_PRICE: u32 = 6;

/// What it costs to use an ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Price {
    /// The same on every board.
    Points(u32),
    /// A percentage of the key, but never very little.
    Key(u32),
    /// A percentage of the key, for what makes the key itself cheaper.
    Share(u32),
}

use Price::{Key, Points, Share};

/// The abilities a pawn pays for each time they do something, by their name in
/// `abilities.txt`. It cannot use them with fewer points. Those with a price in
/// their [`Power`](super::changes::Power) or that ask for it are not here.
pub(super) const PRICES: &[(&str, Price)] = &[
    // The effect grows with the board or with the key.
    ("Mirror Image", Key(50)),
    ("Teleporter", Key(50)),
    ("Rocket", Key(50)),
    ("Trampler", Key(50)),
    ("Exile", Key(50)),
    ("Stand Down", Key(50)),
    ("Guardian Angel", Key(40)),
    ("Tough", Key(40)),
    ("Time Out", Key(33)),
    ("Charge", Key(33)),
    ("Scramble", Key(33)),
    ("Equalizer", Key(33)),
    ("Homing Key", Key(33)),
    ("Backup Key", Key(33)),
    ("Emergency Exit", Key(25)),
    ("Disarm", Key(25)),
    ("Trapper", Key(25)),
    ("Wormhole", Key(25)),
    ("Key Shuffle", Key(25)),
    ("Sabotage", Key(25)),
    ("Care Package", Key(25)),
    ("Shapeshifter", Key(25)),
    ("Juggler", Key(25)),
    ("Down Payment", Share(27)),
    // A roll, a turn or a bonus is worth the same on any board.
    ("Double Bonus", Points(10)),
    ("Wildcard", Points(6)),
    ("Extra Time", Points(5)),
    ("Encore", Points(4)),
    ("Benched", Points(4)),
    ("Stop the Clock", Points(4)),
    ("Hex", Points(4)),
    ("Confuse", Points(4)),
    ("Overrule", Points(3)),
];

/// The points that make a key on a board, without abilities.
pub fn key_points(board: &Board) -> u32 {
    let work = board.trip_length() as f64 * (board.pawn_count() as f64).sqrt();
    let steps = (work / KEY_DIVISOR / KEY_STEP).round();
    ((steps * KEY_STEP) as u32).max(LEAST_KEY)
}

impl Match {
    /// The points that make a key, without abilities.
    pub fn key_points(&self) -> u32 {
        key_points(&self.board)
    }

    /// A percentage of the key, in points.
    pub(super) fn key_share(&self, percent: u32) -> u32 {
        (self.key_points() * percent + 50) / 100
    }

    /// A distance meant for the usual board, longer on a longer one.
    pub(super) fn long(&self, squares: i64) -> i64 {
        let ring = self.ring().max(USUAL_RING) as i64;
        let usual = USUAL_RING as i64;
        (squares * ring + usual / 2) / usual
    }

    /// What Care Package gives: less than it costs.
    pub(super) fn gift(&self) -> u32 {
        self.key_share(20).max(LEAST_PRICE - 1)
    }

    /// The points an ability takes when it does something, or 0.
    pub(super) fn price(&self, id: u16) -> u32 {
        match catalog::get(id).price {
            None => 0,
            Some(Points(n)) => n,
            Some(Share(percent)) => self.key_share(percent),
            Some(Key(percent)) => self.key_share(percent).max(LEAST_PRICE),
        }
    }

    /// The points using an ability takes, however it is paid, or 0.
    pub fn cost_to_use(&self, id: u16) -> u32 {
        self.price(id) + catalog::power(id).map_or(0, |p| p.price)
    }

    /// The effect of an ability, with the numbers of this board.
    pub fn effect_text(&self, id: u16) -> String {
        self.fill(catalog::get(id).effect)
    }

    /// The limits and costs of an ability, with the numbers of this board.
    pub fn nerf_text(&self, id: u16) -> String {
        let nerf = self.fill(catalog::get(id).nerf);
        match self.price(id) {
            0 => nerf,
            n => format!("Costs {n} points. {nerf}").trim_end().into(),
        }
    }

    /// Writes the numbers that depend on the board: `{key:80}` is a percentage
    /// of the key, `{far:20}` a distance, and `{gift}` what is given.
    fn fill(&self, text: &str) -> String {
        let mut filled = String::new();
        let mut rest = text;
        while let Some((before, (name, after))) = rest
            .split_once('{')
            .and_then(|(before, more)| Some((before, more.split_once('}')?)))
        {
            let (what, n) = name.split_once(':').unwrap_or((name, "0"));
            let n: u32 = n.parse().unwrap_or(0);
            let number = match what {
                "key" => self.key_share(n),
                "below" => self.key_share(n) - 1,
                "far" => self.long(n.into()) as u32,
                _ => self.gift(),
            };
            filled += before;
            filled += &number.to_string();
            rest = after;
        }
        filled + rest
    }
}

#[cfg(test)]
mod tests {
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

    fn id(name: &str) -> u16 {
        catalog::numbers()
            .find(|&n| catalog::get(n).name == name)
            .unwrap_or_else(|| panic!("no {name}"))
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
            for (name, _) in PRICES {
                let price = g.price(id(name));
                assert!((3..g.key_points()).contains(&price), "{name}: {price}");
            }
            // It never pays to give points to oneself.
            assert!(g.gift() < g.price(id("Care Package")));
        }
    }

    #[test]
    fn texts_have_the_numbers_of_the_board() {
        for g in [on(6, 4, 17), on(6, 6, 51)] {
            for n in catalog::numbers() {
                let text = g.effect_text(n) + &g.nerf_text(n);
                assert!(!text.contains(['{', '}']), "{text}");
            }
        }
        let g = on(6, 6, 51);
        let rocket = id("Rocket");
        assert!(g.effect_text(rocket).contains("60 cells"));
        assert!(g
            .nerf_text(rocket)
            .starts_with("Costs 30 points. Once per turn"));
        assert!(g.effect_text(id("Altar")).contains("48 points"));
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
        for n in catalog::numbers() {
            if boards[0].cost_to_use(n) > 0 {
                row(catalog::get(n).name, &|g| g.cost_to_use(n));
            }
        }
    }
}
