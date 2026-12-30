//! What the key and the strongest abilities cost, in points.
//!
//! The key costs more on a board with longer trips and more pawns, because the
//! match is longer and more points can be banked in it. What is bought with
//! points then costs a part of it, unless what it gives is worth the same on any
//! board, as a roll is.

use crate::board::Board;

use super::catalog::AbilityRef;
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

/// What a pawn pays for its ability each time it does something. It cannot use
/// it with fewer points. The price of a [`Power`](super::changes::Power) is another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Price {
    /// The same on every board, for what is worth the same on any: a roll, a turn
    /// or a bonus.
    Points(u32),
    /// A percentage of the key, but never very little, for an effect that grows
    /// with the board or with the key.
    Key(u32),
    /// A percentage of the key, for what makes the key itself cheaper.
    Share(u32),
}

use Price::{Key, Points, Share};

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
    pub(super) fn price(&self, ability: AbilityRef) -> u32 {
        match ability.price {
            None => 0,
            Some(Points(n)) => n,
            Some(Share(percent)) => self.key_share(percent),
            Some(Key(percent)) => self.key_share(percent).max(LEAST_PRICE),
        }
    }

    /// The points using an ability takes, however it is paid, or 0.
    pub fn cost_to_use(&self, ability: AbilityRef) -> u32 {
        self.price(ability) + ability.power().map_or(0, |p| p.price)
    }

    /// The effect of an ability, with the numbers of this board.
    pub fn effect_text(&self, ability: AbilityRef) -> String {
        self.fill(ability.effect)
    }

    /// The limits and costs of an ability, with the numbers of this board.
    pub fn nerf_text(&self, ability: AbilityRef) -> String {
        let nerf = self.fill(ability.nerf);
        match self.price(ability) {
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
mod tests;
