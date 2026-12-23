//! The abilities a player starts, with a roll, with a bonus or for free.
//!
//! [`Match::uses_of`] says which are possible, [`Match::do_use`] does them.

use super::*;

/// Abilities that take the roll, or change it.
const WITH_ROLL: &[u16] = &[
    0, 25, 26, 42, 47, 48, 51, 55, 81, 91, 92, 99, 100, 101, 102, 103, 104, 105, 108, 116, 132,
    137, 164, 184, 202, 203, 205, 209, 210, 216, 236, 305, 315, 362, 365, 414, 421, 476, 479, 512,
    520, 521, 534, 536, 691, 706, 764, 802, 846, 854, 893, 899, 931, 932, 933, 934, 935, 936, 937,
    938, 939, 940, 941, 942, 945, 946, 947, 948, 949, 950, 951,
];
/// The one more that does not fit above, by its number.
const CATAPULT: u16 = 952;
/// Those that only change the roll: it is still there after them.
const CHANGES_ROLL: &[u16] = &[42, 92, 99, 100, 105, 108, 132, 137, 691, 706, 764];
/// Those that take a bonus instead of a roll.
const WITH_BONUS: &[u16] = &[202, 203, 205, 209, 210, 216, 236];
/// Every other one, for free or for points.
const FREE: &[u16] = &[
    62, 68, 78, 83, 128, 129, 136, 139, 142, 143, 144, 145, 147, 197, 198, 199, 292, 293, 297, 301,
    311, 323, 334, 339, 380, 397, 400, 402, 430, 441, 445, 450, 451, 463, 481, 510, 511, 519, 527,
    438, 658, 595, 676, 680, 692, 722, 765, 767, 769, 771, 772, 773, 774, 775, 776, 777, 779, 780,
    784, 785, 786, 788, 823, 824, 873, 876, 921, 925, 928, 943, 944, 975, 978, 979,
];
const FREE_META: &[u16] = &[982, 983, 984, 985, 988, 992, 994, 1000, 1003, 1007, 216];
/// Kept rolls, used later for free.
const KEPT: &[u16] = &[414, 521];

/// What a paid ability costs.
fn price(id: u16) -> u32 {
    match id {
        339 | 764 | 769 | 777 | 779 | 785 => 2,
        767 | 772 | 773 | 774 | 775 | 784 | 786 => 3,
        771 | 788 => 4,
        765 | 776 | 780 => 5,
        _ => 0,
    }
}

impl Match {
    /// true if an ability is used without the roll.
    pub(super) fn is_free(&self, id: u16) -> bool {
        let kept = KEPT.contains(&id) && Self::of(self.turn).any(|w| self.var(w, id) > 0);
        let saved = id == 216 && !matches!(self.stage, Stage::Spend { bonus: true, .. });
        kept || saved || !(WITH_ROLL.contains(&id) || id == CATAPULT)
    }

    /// The abilities a pawn can use now: those that are free, or those that take
    /// the roll or the bonus.
    pub(super) fn uses_of(&self, who: Who, free: bool) -> Vec<Action> {
        let mut uses = Vec::new();
        let mut add = |ability: u16| {
            uses.push(Action::Use {
                pawn: who.1,
                ability,
            });
        };
        if !free && self.at_home(who) {
            if let Stage::Spend {
                value,
                bonus: false,
            } = self.stage
            {
                let five = value == SPAWN_ROLL && self.can_exit(who) && self.var(who, 185) == 0;
                if self.bind.is_none() && (five || self.exit_by(who, value).is_some()) {
                    add(0);
                }
            }
        }
        for &id in self.kit(who) {
            if !self.own(who, id) || self.points(who) < price(id) {
                continue;
            }
            let bonus = matches!(self.stage, Stage::Spend { bonus: true, .. });
            let spending = matches!(self.stage, Stage::Spend { bonus: false, .. });
            let possible = if self.is_free(id) {
                let known = FREE.contains(&id) || FREE_META.contains(&id) || KEPT.contains(&id);
                free && known && self.can_use(who, id, 0)
            } else if let (false, Stage::Spend { value, .. }) = (free, self.stage) {
                let right = if WITH_BONUS.contains(&id) {
                    bonus
                } else {
                    spending
                };
                let bound = self
                    .bind
                    .is_some_and(|b| b.what != Only::Any || b.pawn.is_some_and(|p| p != who.1));
                right && !bound && self.can_use(who, id, value)
            } else {
                false
            };
            if possible {
                add(id);
            }
        }
        uses
    }

    /// The pawns an ability can be used on, for those that have a target.
    fn targets(&self, who: Who, id: u16, value: u32) -> Vec<Who> {
        let foes = |reach: usize| self.foes_near(who, reach);
        let any = usize::MAX;
        let allies = |reach: usize| self.allies_near(who, reach);
        let lone = |mut pawns: Vec<Who>| {
            pawns.retain(|&p| self.is_lone(p));
            pawns
        };
        let mut pawns = match id {
            62 | 78 | 297 | 925 | 994 | 1003 => foes(any),
            48 | 771 => lone(foes(6)),
            83 | 198 | 769 => lone(foes(3)),
            103 | 197 | 205 | 784 | 893 | 899 | 81 | 776 | 184 | 846 => lone_or_mate(self, who, id),
            102 | 802 => foes(6),
            479 | 985 => foes(0),
            47 | 305 | 421 => self.allies(who),
            116 | 451 | 430 | 984 | 979 | 992 => self.allies(who),
            463 => allies(3),
            365 | 511 => Self::of(who.0).filter(|&p| p != who).collect(),
            476 => allies(12),
            773 | 774 | 777 => allies(6),
            785 => self.allies(who),
            854 => allies(6),
            775 => foes(1),
            988 | 1000 => self.mates(who),
            975 => {
                let mut near = foes(6);
                near.extend(allies(6));
                near
            }
            203 | 780 | 536 => self.homebodies(who.0),
            _ => Vec::new(),
        };
        let v = value as usize;
        let shut = |p: Who| self.under(Kind::Shield, p);
        pawns.retain(|&p| {
            let ahead = self.ahead(who, p).unwrap_or(0);
            let clear = p.0 == who.0
                || !(self.is_proof(p)
                    || self.is_held(p) && [48, 62, 83, 103, 769, 925].contains(&id));
            clear
                && match id {
                    47 => ahead > 0 && self.gap_of(who, p) <= v,
                    48 => !self.is_loaded(p),
                    81 => ahead == 1,
                    83 => ahead > 1 || self.gap_of(who, p) > 1,
                    102 | 802 | 365 => self.points(p) > 0,
                    103 => {
                        self.gap_of(who, p) <= v
                            && !self.is_loaded(p)
                            && !self.on_safe(p)
                            && !self.on_safe(who)
                    }
                    116 | 305 => !self.has_key(p) && (id == 116 || self.on_safe(p)),
                    184 => !shut(p),
                    197 => !self.is_loaded(p) && self.cell(p) != Some(self.start(p.0)),
                    198 => !shut(p),
                    421 => ahead > 0 && self.gap_of(who, p) <= v && self.can_donate(who, p),
                    451 => !self.has_key(p) && !self.team_key(p.0),
                    476 => !self.with(p, who) && self.is_lone(p),
                    479 => self.has_key(p),
                    511 => self.points(p) >= 3,
                    774 => !self.with(p, who),
                    775 => self.in_barrier(p) && !self.is_fortified(p),
                    776 => ahead == 1 && !shut(p),
                    777 => !self.has_key(p),
                    785 => self.can_hop(p, 2),
                    854 => ahead > 0 && ahead <= 6 && self.is_lone(p),
                    893 => self.gap_of(who, p) == v && !self.on_safe(p) && !shut(p),
                    899 => self.ahead(p, who) == Some(1) && !self.on_safe(p) && !shut(p),
                    203 | 780 | 536 => self.can_exit(p),
                    297 => !self.under(Kind::Marked, p),
                    975 | 988 | 992 | 985 | 1000 | 1003 => {
                        let lendable =
                            |&id: &u16| id != 975 && catalog::get(id).limit != Some(Limit::Game);
                        !self.kit(p).is_empty() && (id != 975 || self.kit(p).iter().any(lendable))
                    }
                    979 => self.game_spent(p).is_some(),
                    984 => !self.kit(p).is_empty(),
                    _ => true,
                }
        });
        pawns
    }

    fn gap_of(&self, a: Who, b: Who) -> usize {
        match (self.cell(a), self.cell(b)) {
            (Some(a), Some(b)) => self.gap(a, b),
            _ => usize::MAX,
        }
    }

    /// An ability a pawn has used for the only time it could.
    fn game_spent(&self, who: Who) -> Option<u16> {
        self.kit(who)
            .iter()
            .copied()
            .find(|&id| id != 979 && self.spent.get(&(who, id)) == Some(&Limit::Game))
    }

    fn can_use(&self, who: Who, id: u16, value: u32) -> bool {
        let team = who.0;
        let on = self.cell(who).is_some();
        let key = self.has_key(who);
        let before = self.stage == Stage::Roll;
        let first = before && self.memory.rolls == 0 && self.again == 0;
        let six = value == AGAIN_ROLL && self.roll == Some(AGAIN_ROLL) && self.encore;
        let carrier = self.carrier_of(team);
        // Those that work off the track.
        match id {
            691 => {
                let inside = Self::of(team).filter(|&p| self.inside(p)).count();
                return self.inside(who) && inside >= 2 && value >= 2;
            }
            692 => {
                let gate = self.gate(team);
                let ally = self
                    .team_on(team)
                    .iter()
                    .any(|&p| self.cell(p) == Some(gate));
                return self.inside(who) && ally && !self.team_key(team);
            }
            706 => return self.inside(who) && self.var(who, 706) != i64::from(self.turns[team]),
            722 => {
                let near = |c: Who| {
                    self.allies(c)
                        .iter()
                        .any(|&a| self.throw_from(c, a, 2).is_some_and(|t| t.is_short(2)))
                };
                return self.at_goal(who) && self.memory.passes == 0 && carrier.is_some_and(near);
            }
            144 | 147 | 139 | 982 => return !before || first,
            978 => return true,
            824 | 873 => return on && (id == 824 || first),
            _ if !on => return false,
            _ => {}
        }
        let empty = |n: i64| {
            self.cell(who)
                .map(|c| self.shift(c, n))
                .is_some_and(|c| self.on_cell(c).is_empty())
        };
        match id {
            25 | 55 | 101 | 164 | 315 => {
                let free = match id {
                    55 | 164 => self.var(who, id) == 0,
                    _ => !key,
                };
                free && !self.under(Kind::Shield, who)
            }
            26 => {
                value == SPAWN_ROLL
                    && self
                        .homebodies(team)
                        .iter()
                        .any(|&p| !self.under(Kind::NoExit, p))
                    && !key
            }
            42 => value >= 2 && !self.allies(who).is_empty(),
            51 => six && self.held.is_none(),
            520 | 512 => six && key,
            91 => six && self.var(who, 91) == 0,
            92 => value != AGAIN_ROLL,
            99 => value >= 2,
            100 | 104 | 764 => true,
            105 => six,
            108 => value <= 6,
            132 => self.var(who, 132) == 0,
            137 => self.before_last().is_some(),
            48 | 47 | 103 | 893 | 899 | 102 | 802 | 846 | 854 | 476 | 421 | 365 => {
                let when = match id {
                    846 => self.on_safe(who),
                    854 => self.is_rear(who),
                    476 => key,
                    365 => !key && !self.team_key(team),
                    421 => self.points(who) > 0,
                    _ => true,
                };
                when && !self.targets(who, id, value).is_empty()
            }
            81 | 305 => value == 1 && !key && !self.targets(who, id, value).is_empty(),
            116 | 184 | 479 => {
                value == AGAIN_ROLL
                    && !(id != 184 && key)
                    && !(id == 479 && self.team_key(team))
                    && !self.targets(who, id, value).is_empty()
            }
            202 => {
                key && self
                    .allies(who)
                    .iter()
                    .any(|&a| self.throw_from(who, a, value).is_some())
            }
            203 => !self.targets(who, id, 0).is_empty(),
            205 | 210 | 236 | 216 | 209 => {
                let bonus = self.bonus;
                let earned = bonus.is_some_and(|b| b.capture && b.earner == who.1);
                match id {
                    205 => earned && !self.targets(who, id, 0).is_empty(),
                    210 => {
                        earned
                            && self
                                .team_on(team)
                                .iter()
                                .filter(|&&p| !self.has_key(p))
                                .count()
                                >= 2
                    }
                    236 => bonus.is_some_and(|b| b.capture) && value >= 20,
                    209 => !self.memory.won_duel,
                    _ if value == 0 => {
                        let saved = self.var(who, 216);
                        saved > 0 && saved % 1000 != i64::from(self.turns[team] % 1000)
                    }
                    _ => earned && self.var(who, 216) == 0,
                }
            }
            362 => {
                let back = moves::Way::hop(true, false);
                self.can_bank(who, value)
                    && self
                        .route(who, i64::from(value), back)
                        .is_some_and(|p| self.can_end(&p))
            }
            414 => {
                if value > 0 {
                    self.team_key(team) && self.var(who, id) == 0
                } else {
                    !self.team_key(team) && self.team_on(team).iter().any(|&p| self.can_bank(p, 1))
                }
            }
            521 => {
                if value > 0 {
                    self.var(who, id) == 0
                } else {
                    let kept = self.var(who, id) as u32;
                    key && self
                        .allies(who)
                        .iter()
                        .any(|&a| self.throw_from(who, a, kept).is_some())
                }
            }
            534 => key && !self.drop_cells(who, value).is_empty(),
            536 => {
                let start = self.start(team);
                key && !self.targets(who, id, 0).is_empty()
                    && self.near_cell(who, start, value as usize)
                    && self.cell(who) != Some(start)
            }
            931..=952 if id != 943 && id != 944 => !self.token_cells(who, id).is_empty(),
            // The free ones.
            128 | 129 | 136 | 142 | 143 | 595 => {
                before
                    && match id {
                        129 => first && !self.team_key(team),
                        142 => self.var(who, 142) == 0,
                        143 => self.last_foe_roll().is_some(),
                        595 => key && !self.allies(who).is_empty(),
                        _ => true,
                    }
            }
            68 | 928 => !self.foes(team).is_empty() && (id == 68 || self.is_last(team)),
            145 => self.var(who, 145) == 0,
            199 => !key,
            198 | 62 | 78 | 83 | 197 | 297 | 771 | 769 | 451 | 773 | 774 | 775 | 776 | 777
            | 780 | 784 | 785 | 975 | 979 | 984 | 985 | 988 | 992 | 1000 | 1003 => {
                !self.targets(who, id, 0).is_empty()
            }
            925 | 994 => self.foes(team).len() >= 2,
            292 => !self.spots().is_empty(),
            293 => !self.safe_near(who, 6).is_empty(),
            301 | 311 => true,
            323 => {
                self.in_barrier(who)
                    && (self.can_shift_barrier(who, 1) || self.can_shift_barrier(who, -1))
            }
            334 => empty(1) || empty(-1),
            339 => self.can_hop(who, 1),
            380 => self.var(who, 380) == 1 && !self.team_key(team),
            397 | 680 => true,
            400 => !self.team_key(team),
            402 => key && first,
            430 => self.var(who, 430) == 0 && !self.allies(who).is_empty(),
            441 => key,
            438 => {
                key && self.cell(who) == Some(self.start(team))
                    && self.homebodies(team).iter().any(|&p| self.can_exit(p))
            }
            658 => {
                self.cell(who) == Some(self.gate(team))
                    && carrier
                        .is_some_and(|c| c != who && self.near(c, who, 6) && !self.with(c, who))
            }
            450 => self.points(who) > 0 && (empty(1) || empty(-1)),
            445 | 481 => carrier.is_some_and(|c| c != who && self.cell(c).is_some()),
            463 => key && !self.targets(who, id, 0).is_empty(),
            510 => {
                key && self
                    .allies(who)
                    .iter()
                    .any(|&a| self.throw_from(who, a, 1).is_some())
            }
            511 => {
                key && !self.targets(who, id, 0).is_empty()
                    && self
                        .allies(who)
                        .iter()
                        .any(|&a| self.throw_from(who, a, 3).is_some())
            }
            519 => {
                self.memory.passes == 0
                    && carrier.is_some_and(|c| self.throw_from(c, who, 3).is_some())
            }
            527 => key && !self.allies(who).is_empty(),
            676 => !key && !self.under(Kind::Open, who),
            765 => matches!(self.stage, Stage::Spend { .. } | Stage::End),
            767 => !self.under(Kind::Shield, who),
            772 => self
                .cell(who)
                .and_then(|c| self.next_safe(c, -1))
                .is_some_and(|c| self.has_room(who, c)),
            779 => carrier.is_some_and(|c| self.near(c, who, 2)),
            786 => carrier.is_some_and(|c| self.can_hop(c, 2)),
            788 => self.next_cost[team].is_none(),
            823 => {
                !self.tokens.iter().any(|t| t.ability == 823 && t.by == who) && !self.team_key(team)
            }
            876 => {
                !key && self
                    .cell(who)
                    .is_some_and(|c| self.ring() > 34 && self.has_room(who, self.shift(c, 34)))
            }
            921 => self.allies(who).iter().any(|&a| self.can_hop(a, 3)),
            943 => self.tokens.iter().any(|t| t.by.0 == team),
            944 => !self.tokens.is_empty(),
            983 => self.var(who, 983) > 0,
            1007 => true,
            _ => false,
        }
    }

    /// Uses an ability. false if it leaves the roll to be spent.
    pub(super) fn do_use(&mut self, who: Who, id: u16) -> Res<bool> {
        let team = who.0;
        let value = match self.stage {
            Stage::Spend { value, .. } => value,
            _ => 0,
        };
        if id == 0 {
            self.exit_with(who, value)?;
            return Ok(true);
        }
        let targets = self.targets(who, id, value);
        // Those with something else to choose are noted once it is chosen.
        let turns_back = [128, 595].contains(&id);
        if !turns_back && ![414, 521, 216].contains(&id) {
            self.fire(who, id);
        }
        self.pay(who, price(id));
        if WITH_ROLL.contains(&id) && !CHANGES_ROLL.contains(&id) && !WITH_BONUS.contains(&id) {
            self.last_used = Some(who.1);
        }
        let own = Bind {
            pawn: Some(who.1),
            what: Only::Any,
        };
        let step = Bind {
            what: Only::Move,
            ..own
        };
        let throw = Bind {
            what: Only::Pass,
            ..own
        };
        match id {
            // Rolls that become something else.
            92 => {
                self.change_roll(AGAIN_ROLL, true)?;
                self.bind = Some(own);
            }
            100 | 706 | 764 => {
                let new = self.die()?;
                self.change_roll(new, true)?;
                if id == 100 {
                    self.bind = Some(own);
                }
                if id == 706 {
                    self.set(who, 706, i64::from(self.turns[team]));
                }
            }
            137 => {
                if let Some(new) = self.before_last() {
                    self.change_roll(new, true)?;
                }
            }
            108 => {
                self.change_roll(7 - value.min(6), false)?;
                self.bind = Some(own);
            }
            104 => {
                let sum = value + self.die()?;
                if sum > 7 {
                    self.news
                        .push(format!("got {sum}, which wastes both rolls"));
                    return Ok(true);
                }
                self.stage = Stage::Spend {
                    value: sum,
                    bonus: false,
                };
                self.bind = Some(own);
            }
            105 => {
                let next = self.die()?;
                self.encore = false;
                if next == AGAIN_ROLL {
                    self.sixth()?;
                }
                let labels = [format!("{value} first"), format!("{next} first")];
                let i = self.pick_label(who, id, "in which order?", &labels)?;
                let (now, later) = if i == 0 { (value, next) } else { (next, value) };
                self.rests.push((later, None));
                self.stage = Stage::Spend {
                    value: now,
                    bonus: false,
                };
            }
            42 | 99 | 691 => {
                let numbers: Vec<u32> = (1..value).collect();
                let n = self.pick_number(who, id, "how much of it goes first?", &numbers)?;
                let other = if id == 99 {
                    Some(who)
                } else {
                    let mut others: Vec<Who> = Self::of(team).filter(|&p| p != who).collect();
                    others.retain(|&p| {
                        if id == 42 {
                            self.cell(p).is_some()
                        } else {
                            self.inside(p)
                        }
                    });
                    self.pick(who, id, "who uses the rest?", &others, false)?
                };
                let bind = |p: Option<Who>| Bind {
                    pawn: p.map(|p| p.1),
                    what: if id == 99 { Only::Any } else { Only::Move },
                };
                self.rests.push((value - n, Some(bind(other))));
                self.bind = Some(bind(Some(who)));
                self.stage = Stage::Spend {
                    value: n,
                    bonus: false,
                };
            }
            132 => self.set(who, 132, 1),
            // Rolls kept for later.
            51 => self.held = Some((value, step)),
            520 => self.held = Some((value, throw)),
            512 => {
                self.held = Some((0, throw));
                self.memory.clear_pass = true;
            }
            55 | 91 | 164 => self.set(who, id, i64::from(if id == 91 { 1 } else { value })),
            414 if !self.is_free(id) => self.set(who, id, i64::from(value)),
            521 if !self.is_free(id) => self.set(who, id, i64::from(value)),
            414 => {
                let kept = self.var(who, id) as u32;
                let mut pawns = self.team_on(team);
                pawns.retain(|&p| self.can_bank(p, kept));
                if let Some(p) = self.pick(who, id, "bank it on whom?", &pawns, true)? {
                    self.fire(who, id);
                    self.set(who, id, 0);
                    self.bank(p, kept)?;
                }
            }
            521 => {
                let kept = self.var(who, id) as u32;
                if self.offer_throw(who, kept, id, None)? {
                    self.fire(who, id);
                    self.set(who, id, 0);
                }
            }
            // Before the roll.
            128 => {
                let sides: Vec<u32> = (1..=6).collect();
                let n = self.pick_number(who, id, "which number?", &sides)?;
                self.fire(who, id);
                self.rolled(n)?;
            }
            143 => {
                if let Some(n) = self.last_foe_roll() {
                    self.rolled(n)?;
                }
            }
            129 => {
                self.gain((who, id), who, 4)?;
                self.after_action()?;
            }
            136 => {
                let sum = self.die()? + self.die()?;
                self.memory.rolls += 1;
                self.roll = Some(sum);
                self.bind = Some(step);
                self.wait_to_spend(sum, false);
            }
            142 => {
                let labels = ["Odd", "Even"].map(String::from);
                let call = self.pick_label(who, id, "odd or even?", &labels)?;
                self.set(who, 142, call as i64 + 1);
            }
            595 => {
                let allies = self.allies(who);
                if let Some(to) = self.pick(
                    who,
                    id,
                    "pass the key to whom, before rolling?",
                    &allies,
                    true,
                )? {
                    self.fire(who, id);
                    let n = self.die()?;
                    self.memory.rolls += 1;
                    self.roll = Some(n);
                    if n == AGAIN_ROLL {
                        self.sixth()?;
                    }
                    self.set(who, id, Self::code(to));
                    match self.throw_from(who, to, n) {
                        Some(throw) => self.throw_key(throw)?,
                        None => self.news.push(format!("rolled {n}, too short to pass")),
                    }
                    self.set(who, id, 0);
                    self.after_action()?;
                }
            }
            873 => {
                self.affect(Kind::Shield, (team, TEAM), who, id, End::Start(team));
                self.extra.clear();
                self.memory.ended = true;
                self.stage = Stage::End;
                self.finish_turn()?;
            }
            // Bonuses spent on something else.
            202 => return self.offer_throw(who, value, id, None),
            203 | 780 => {
                if let Some(p) = self.pick(who, id, "who comes out?", &targets, false)? {
                    self.come_out(p, false)?;
                }
            }
            205 => self.push_foe(who, id, &targets, -10)?,
            209 => self.memory.won_duel = true,
            210 => {
                self.offer_swap(who, id)?;
            }
            236 => self.extra.extend([false; 2]),
            216 if value > 0 => {
                self.set(
                    who,
                    id,
                    i64::from(value) * 1000 + i64::from(self.turns[team] % 1000),
                );
            }
            216 => {
                self.fire(who, id);
                let n = (self.var(who, id) / 1000) as u32;
                self.set(who, id, 0);
                let bonus = Bonus {
                    n,
                    earner: who.1,
                    capture: true,
                    own: false,
                };
                if matches!(self.stage, Stage::Roll | Stage::End) {
                    if self.stage == Stage::Roll {
                        // The roll comes after it.
                        self.extra.push(self.quiet);
                    }
                    self.start_bonus(bonus)?;
                } else {
                    self.bonuses.push(bonus);
                }
            }
            // Moving itself or its allies.
            25 => {
                let points = self.points(who);
                self.send_home(who);
                self.pawn_mut(who).points = points;
            }
            26 => {
                let cell = self.cell(who);
                self.send_home(who);
                let mut others = self.homebodies(team);
                others.retain(|&p| p != who && !self.under(Kind::NoExit, p));
                if let (Some(p), Some(cell)) = (
                    self.pick(who, id, "who takes its place?", &others, false)?,
                    cell,
                ) {
                    self.news.push("brought a pawn out".into());
                    let to = self.progress_after_exit(p, cell);
                    self.put(p, Some(to), &[]);
                    self.after_exit(p, false)?;
                }
            }
            47 | 116 | 305 | 463 | 773 => {
                if let Some(p) = self.pick(who, id, "swap places with whom?", &targets, false)? {
                    self.swap_places(who, id, who, p)?;
                }
            }
            481 | 658 => {
                if let Some(c) = self.carrier_of(team) {
                    self.swap_places(who, id, who, c)?;
                }
            }
            476 | 854 => {
                if let Some(cell) = self
                    .pick(who, id, "jump to whom?", &targets, false)?
                    .and_then(|p| self.cell(p))
                {
                    self.jump(who, cell, false)?;
                }
            }
            774 => {
                if let (Some(p), Some(cell)) = (
                    self.pick(who, id, "who comes?", &targets, false)?,
                    self.cell(who),
                ) {
                    self.jump(p, cell, false)?;
                }
            }
            772 => {
                if let Some(safe) = self.cell(who).and_then(|c| self.next_safe(c, -1)) {
                    self.jump(who, safe, false)?;
                }
            }
            876 => {
                if let Some(cell) = self.cell(who) {
                    self.jump(who, self.shift(cell, 34), false)?;
                }
            }
            339 => {
                let most = (self.points(who) + 2) / 2;
                let numbers: Vec<u32> = (1..=most.min(3))
                    .filter(|&n| self.can_hop(who, i64::from(n)))
                    .collect();
                let n = self.pick_number(who, id, "how many squares?", &numbers)?;
                self.pay(who, 2 * n.saturating_sub(1));
                self.hop((who, id), who, i64::from(n), false)?;
            }
            362 => {
                self.hop((who, id), who, -i64::from(value), false)?;
                self.bank(who, value)?;
            }
            785 => {
                if let Some(p) = self.pick(who, id, "who moves 2?", &targets, false)? {
                    self.hop((who, id), p, 2, false)?;
                }
            }
            786 => {
                if let Some(c) = self.carrier_of(team) {
                    self.hop((who, id), c, 2, false)?;
                }
            }
            921 => self.offer_all((who, id), 3)?,
            323 => {
                let mut ways = vec![1, -1];
                ways.retain(|&n| self.can_shift_barrier(who, n));
                let labels: Vec<String> = ways
                    .iter()
                    .map(|&n| if n > 0 { "Forward" } else { "Back" }.to_string())
                    .collect();
                let i = self.pick_label(who, id, "which way?", &labels)?;
                let way = ways.get(i).copied().unwrap_or(1);
                let mates = self.mates(who);
                if let Some(cell) = self.cell(who).map(|c| self.shift(c, way)) {
                    for p in mates.into_iter().chain([who]) {
                        self.jump(p, cell, false)?;
                    }
                }
            }
            // Shields and walls.
            101 | 767 => self.shield(who, id),
            777 => {
                if let Some(p) = self.pick(who, id, "protect whom?", &targets, false)? {
                    self.shield(p, id);
                }
            }
            315 => self.affect(Kind::Wall, who, who, id, End::Start(team)),
            // Foes that move.
            48 => self.push_foe(who, id, &targets, -i64::from(value))?,
            81 => self.push_foe(who, id, &targets, 3)?,
            769 => self.push_foe(who, id, &targets, -1)?,
            68 | 928 => {
                let steps = if id == 68 { -1 } else { -3 };
                for f in self.foes(team) {
                    self.hop((who, id), f, steps, false)?;
                }
            }
            83 => {
                if let Some(f) = self.pick(who, id, "lure whom?", &targets, false)? {
                    let step = self.toward(f, who);
                    let steps = self.gap_of(f, who) as i64 - 1;
                    self.hop((who, id), f, step * steps, false)?;
                }
            }
            62 | 103 => {
                if let Some(f) = self.pick(who, id, "swap places with whom?", &targets, false)? {
                    self.swap_places(who, id, who, f)?;
                }
            }
            925 => {
                let mut foes = self.foes(team);
                if let Some(a) = self.pick(who, id, "swap which foe?", &foes, false)? {
                    foes.retain(|&f| f != a);
                    if let Some(b) = self.pick(who, id, "with which one?", &foes, false)? {
                        self.swap_places(who, id, a, b)?;
                    }
                }
            }
            197 => {
                if let Some(f) = self.pick(who, id, "send back whom?", &targets, false)? {
                    if self.start_is_free(f) && self.hit(who, id, f)? {
                        self.jump_to(f, 0, false)?;
                    }
                }
            }
            775 => {
                if let Some(f) = self.pick(who, id, "break which barrier?", &targets, false)? {
                    self.break_barrier(who, id, f)?;
                }
            }
            846 => {
                if let Some(f) = self.pick(who, id, "duel whom?", &targets, false)? {
                    self.dueled = true;
                    let (ours, theirs) = (self.die()?, self.die()?);
                    let loser = if ours > theirs { f } else { who };
                    if ours != theirs {
                        self.hop((who, id), loser, -2, false)?;
                    }
                }
            }
            // Foes that go home.
            184 | 776 | 893 | 899 => {
                if let Some(f) = self.pick(who, id, "capture whom?", &targets, false)? {
                    self.strike(who, id, f)?;
                }
            }
            198 => {
                if let Some(f) = self.pick(who, id, "capture whom?", &targets, false)? {
                    if self.die()? >= 5 {
                        self.strike(who, id, f)?;
                    } else {
                        if self.has_key(who) {
                            self.lose_key(who, None, 0)?;
                        }
                        self.send_home(who);
                    }
                }
            }
            199 => match self.die()? {
                1 => self.send_home(who),
                6 => {
                    for f in self.foes_near(who, 6) {
                        if self.is_lone(f) {
                            self.strike(who, id, f)?;
                        }
                    }
                }
                _ => {}
            },
            // Foes that cannot do something.
            78 => {
                if let Some(f) = self.pick(who, id, "confuse whom?", &targets, false)? {
                    if self.hit(who, id, f)? {
                        let end = self.next_turn(f.0);
                        self.affect(Kind::Backward, f, who, id, end);
                    }
                }
            }
            771 => {
                if let Some(f) = self.pick(who, id, "stop whom?", &targets, false)? {
                    self.stun(who, id, f)?;
                }
            }
            144 | 147 | 397 | 680 => {
                if let Some(foe) = self.pick_team(who, id)? {
                    match id {
                        144 => self.skips[foe] += 1,
                        147 => self.set(who, id, foe as i64 + 1),
                        397 => self.surcharge[foe] += 3,
                        _ => {
                            let end = self.next_turn(foe);
                            self.affect(Kind::Shut, (foe, TEAM), who, id, end);
                        }
                    }
                }
            }
            824 => {
                for foe in self.others(team).collect::<Vec<_>>() {
                    self.affect(Kind::NoBank, (foe, TEAM), who, id, End::Start(team));
                }
            }
            297 | 784 => {
                if let Some(f) = self.pick(who, id, "mark whom?", &targets, false)? {
                    if self.hit(who, id, f)? {
                        let (kind, end) = if id == 297 {
                            (Kind::Marked, End::Never)
                        } else {
                            (Kind::Prey, End::Start(team))
                        };
                        self.affect(kind, f, who, id, end);
                    }
                }
            }
            // Turns and rolls.
            139 => self.extra_turns.push(team),
            145 => {
                let good = self.die()? >= 4;
                self.set(who, id, if good { 1 } else { 2 });
            }
            765 => {
                self.extra.push(false);
                if self.stage == Stage::End {
                    self.next_roll();
                }
            }
            // Points.
            102 | 802 => {
                if let Some(f) = self.pick(who, id, "take points from whom?", &targets, false)? {
                    let taken = self.lose((who, id), f, 3)?;
                    if id == 802 {
                        self.gain((who, id), who, taken)?;
                    }
                }
            }
            365 => {
                if let Some(a) = self.pick(who, id, "whose points?", &targets, false)? {
                    let numbers: Vec<u32> = (1..=self.points(a).min(3)).rev().collect();
                    let n = self.pick_number(who, id, "how many?", &numbers)?;
                    self.donate(a, who, Some(n))?;
                }
            }
            451 => {
                if let Some(a) = self.pick(who, id, "who gets 5 points?", &targets, false)? {
                    self.gain((who, id), a, 5)?;
                }
            }
            400 => {
                if self.die()? == 6 {
                    self.gain((who, id), who, KEY_POINTS)?;
                }
            }
            380 => {
                self.pawn_mut(who).points = 0;
                self.forge(who, 0, None)?;
            }
            788 => self.lower_cost(team, 10),
            421 => {
                if let Some(a) = self.pick(who, id, "send its points to whom?", &targets, false)? {
                    let (Some(from), Some(to)) = (self.cell(who), self.cell(a)) else {
                        return Ok(true);
                    };
                    if self.gauntlet(who, from, to, value)? {
                        self.donate(who, a, None)?;
                    } else {
                        self.pawn_mut(who).points = 0;
                    }
                }
            }
            430 => {
                if let Some(a) = self.pick(who, id, "mark which ally?", &targets, false)? {
                    self.set(who, id, Self::code(a));
                }
                // Its limit is for giving, not for this.
                self.spent.remove(&(who, id));
            }
            450 => {
                if let Some(cell) = self.cell(who) {
                    let mut cells = vec![self.shift(cell, 1), self.shift(cell, -1)];
                    cells.retain(|&c| self.on_cell(c).is_empty());
                    if let Some(c) = self.pick_cell(who, id, "where?", &cells)? {
                        let n = std::mem::take(&mut self.pawn_mut(who).points);
                        self.mark(who, id, c, n, None);
                    }
                }
            }
            // The key.
            438 => {
                let mut homebodies = self.homebodies(team);
                homebodies.retain(|&p| self.can_exit(p));
                if let Some(p) =
                    self.pick(who, id, "who comes out with the key?", &homebodies, false)?
                {
                    self.come_out(p, false)?;
                    if self.cell(p).is_some() && self.has_key(who) {
                        self.pawn_mut(p).points = 0;
                        self.move_key(who, p)?;
                    }
                }
            }
            402 => {
                self.lose_key(who, None, 0)?;
                if !self.team_key(team) {
                    self.pawn_mut(who).points = 8;
                }
            }
            441 => {
                if let Some(cell) = self.cell(who) {
                    self.pawn_mut(who).has_key = false;
                    self.mark(who, id, cell, 0, None);
                }
            }
            445 | 779 => {
                if let Some(c) = self.carrier_of(team) {
                    self.move_key(c, who)?;
                }
            }
            479 => {
                if let Some(f) = self.pick(who, id, "steal whose key?", &targets, false)? {
                    if self.hit(who, id, f)? {
                        self.pawn_mut(f).has_key = false;
                        self.key_gone(f.0);
                        self.pawn_mut(who).points = 0;
                        self.take_key(who)?;
                    }
                }
            }
            692 => {
                let gate = self.gate(team);
                let mut allies = self.team_on(team);
                allies.retain(|&p| self.cell(p) == Some(gate));
                if let Some(a) = self.pick(who, id, "who gets the key?", &allies, false)? {
                    self.pawn_mut(a).points = 0;
                    self.take_key(a)?;
                }
            }
            676 => self.affect(Kind::Open, (team, TEAM), who, id, End::Now),
            510 => {
                self.offer_throw(who, 1, id, None)?;
            }
            511 => {
                if let Some(a) = self.pick(who, id, "who pays 3 points?", &targets, false)? {
                    if self.offer_throw(who, 3, id, None)? {
                        self.pay(a, 3);
                    }
                }
            }
            519 => {
                if let Some(throw) = self
                    .carrier_of(team)
                    .and_then(|c| self.throw_from(c, who, 3))
                {
                    self.throw_key(throw)?;
                }
            }
            722 => {
                if let Some(c) = self.carrier_of(team) {
                    self.offer_throw(c, 2, id, None)?;
                }
            }
            527 => {
                let n = self.die()?;
                if n == 1 {
                    self.lose_key(who, None, 0)?;
                } else {
                    self.offer_throw(who, n, id, None)?;
                }
            }
            534 => {
                let cells = self.drop_cells(who, value);
                if let (Some(from), Some(to)) = (
                    self.cell(who),
                    self.pick_cell(who, id, "leave the key where?", &cells)?,
                ) {
                    if self.gauntlet(who, from, to, value)? {
                        self.pawn_mut(who).has_key = false;
                        self.mark(who, id, to, 0, None);
                    } else {
                        self.lose_key(who, None, 0)?;
                    }
                }
            }
            536 => {
                let start = self.start(team);
                if let Some(from) = self.cell(who) {
                    if !self.gauntlet(who, from, start, value)? {
                        self.lose_key(who, None, 0)?;
                    } else if let Some(p) =
                        self.pick(who, id, "who comes out with the key?", &targets, false)?
                    {
                        self.come_out(p, false)?;
                        if self.cell(p).is_some() {
                            self.pawn_mut(p).points = 0;
                            self.move_key(who, p)?;
                        }
                    }
                }
            }
            // Markers.
            292 => {
                let spots = self.spots();
                if let Some(c) = self.pick_cell(who, id, "which square is safe?", &spots)? {
                    let old: Vec<usize> = (0..self.tokens.len())
                        .filter(|&i| self.tokens[i].ability == 292 && self.tokens[i].by == who)
                        .collect();
                    if old.len() >= 2 {
                        self.tokens.remove(old[0]);
                    }
                    self.mark(who, id, c, 0, None);
                }
            }
            293 => {
                let cells = self.safe_near(who, 6);
                if let Some(c) = self.pick_cell(who, id, "which square protects no one?", &cells)? {
                    self.mark(who, id, c, 0, Some(team));
                }
            }
            301 | 311 | 823 => {
                let cells: Vec<usize> = (0..self.ring())
                    .filter(|&c| self.is_safe(c) && (id != 823 || self.near_cell(who, c, 12)))
                    .collect();
                if let Some(c) = self.pick_cell(who, id, "mark which safe square?", &cells)? {
                    self.mark(who, id, c, 0, None);
                }
                if id == 823 {
                    // Its limit is for the points.
                    self.spent.remove(&(who, id));
                }
            }
            334 => {
                if let Some(cell) = self.cell(who) {
                    let mut cells = vec![self.shift(cell, 1), self.shift(cell, -1)];
                    cells.retain(|&c| self.on_cell(c).is_empty());
                    if let Some(c) = self.pick_cell(who, id, "block which square?", &cells)? {
                        self.mark(who, id, c, 0, Some(team));
                    }
                }
            }
            931..=952 if id != 943 && id != 944 => {
                if id == 946 {
                    // Its limit is for the rolls.
                    self.spent.remove(&(who, id));
                }
                self.tokens.retain(|t| t.ability != id || t.by != who);
                let many = if [931, 945].contains(&id) { 2 } else { 1 };
                for i in 0..many {
                    let cells = self.token_cells(who, id);
                    let text = match (id, i) {
                        (945, 0) => "where is the real one?",
                        (945, _) => "where is the fake one?",
                        _ => "where does the marker go?",
                    };
                    if let Some(c) = self.pick_cell(who, id, text, &cells)? {
                        let n = match id {
                            935 => 4,
                            945 => u32::from(i == 0),
                            _ => 0,
                        };
                        self.mark(who, id, c, n, None);
                    }
                }
            }
            943 | 944 => {
                let mut tokens = self.tokens.clone();
                tokens.retain(|t| id == 944 || t.by.0 == team);
                let labels: Vec<String> = tokens
                    .iter()
                    .map(|t| format!("{}: {}", self.token_name(t, team), self.cell_name(t.cell)))
                    .collect();
                let i = self.pick_label(who, id, "which marker?", &labels)?;
                let place = tokens
                    .get(i)
                    .and_then(|t| self.tokens.iter().position(|x| x == t));
                if let Some(place) = place {
                    if id == 944 {
                        self.tokens.remove(place);
                    } else {
                        let ways = ["Forward", "Back"].map(String::from);
                        let step = if self.pick_label(who, id, "which way?", &ways)? == 0 {
                            1
                        } else {
                            -1
                        };
                        self.tokens[place].cell = self.shift(self.tokens[place].cell, step);
                    }
                }
            }
            // Abilities.
            975 | 988 | 992 => {
                if let Some(p) = self.pick(who, id, "whose ability?", &targets, false)? {
                    let mut kit = self.kit(p).to_vec();
                    kit.retain(|&x| {
                        ![975, 988, 992].contains(&x)
                            && (id != 975 || catalog::get(x).limit != Some(Limit::Game))
                    });
                    if let Some(&ability) = kit.first() {
                        self.borrow_ability(who, ability);
                    }
                }
            }
            983 => {
                let ability = self.var(who, id) as u16;
                self.set(who, id, 0);
                self.borrow_ability(who, ability);
            }
            1007 => {
                let free = self.unpicked();
                let i = self.random(free.len())?;
                if let Some(&ability) = free.get(i) {
                    self.news
                        .push(format!("got {}", catalog::get(ability).name));
                    self.borrow_ability(who, ability);
                }
            }
            978 => {
                if let Some(ability) = self.pick_unpicked(who, id)? {
                    self.set_kit(who, vec![ability]);
                }
            }
            979 => {
                if let Some(p) = self.pick(who, id, "recharge whom?", &targets, false)? {
                    if let Some(ability) = self.game_spent(p) {
                        self.spent.remove(&(p, ability));
                    }
                }
            }
            982 => {
                let mut team: Vec<Who> = Self::of(team).collect();
                if let Some(a) = self.pick(who, id, "swap whose ability?", &team, false)? {
                    team.retain(|&p| p != a);
                    if let Some(b) = self.pick(who, id, "with whose?", &team, false)? {
                        self.swap_kits(a, b);
                    }
                }
            }
            984 => {
                if let Some(p) = self.pick(who, id, "amplify whom?", &targets, false)? {
                    self.set(p, 984, 1);
                }
            }
            985 | 1000 => {
                if let Some(p) = self.pick(who, id, "swap abilities with whom?", &targets, false)? {
                    if p.0 == team || (!self.keeps_kits(p.0) && self.hit(who, id, p)?) {
                        self.swap_kits(who, p);
                    }
                }
            }
            994 => {
                let mut foes = self.foes(team);
                foes.retain(|&f| !self.keeps_kits(f.0));
                if let Some(a) = self.pick(who, id, "swap whose ability?", &foes, false)? {
                    foes.retain(|&f| f != a);
                    if let Some(b) = self.pick(who, id, "with whose?", &foes, false)? {
                        if self.hit(who, id, a)? && self.hit(who, id, b)? {
                            self.swap_kits(a, b);
                        }
                    }
                }
            }
            1003 => {
                if let Some(f) = self.pick(who, id, "disarm whom?", &targets, false)? {
                    if !self.keeps_kits(f.0) && self.hit(who, id, f)? {
                        let end = self.next_turn(f.0);
                        self.affect(Kind::Mute, f, who, id, end);
                        self.affect(Kind::Mute, f, who, id, End::Now);
                    }
                }
            }
            _ => {}
        }
        Ok(!CHANGES_ROLL.contains(&id))
    }

    /// Brings a pawn out with a roll that is not a forced 5.
    fn exit_with(&mut self, who: Who, value: u32) -> Res {
        let by = if value == SPAWN_ROLL && self.var(who, 185) == 0 {
            None
        } else {
            self.exit_by(who, value)
        };
        self.come_out(who, false)?;
        let Some((w, id)) = by else { return Ok(()) };
        self.fire(w, id);
        if value == AGAIN_ROLL && [1, 20, 701, 901].contains(&id) {
            self.encore = false;
        }
        if id == 1 && self.cell(who).is_some() {
            self.hop((who, id), who, i64::from(value), false)?;
        }
        if id == 31 {
            self.set(who, 31, 1);
        }
        Ok(())
    }

    /// Replaces the roll in hand. Whether it was a 6, and is one now, counts.
    fn change_roll(&mut self, value: u32, counts: bool) -> Res {
        let six = self.roll == Some(AGAIN_ROLL) && !self.quiet && self.again > 0;
        if six {
            self.again -= 1;
            self.encore = false;
        }
        self.roll = Some(value);
        self.stage = Stage::Spend {
            value,
            bonus: false,
        };
        if value == AGAIN_ROLL && counts && !self.quiet {
            self.sixth()?;
        } else if value == AGAIN_ROLL {
            self.quiet = true;
        }
        Ok(())
    }

    /// The last roll of the player before this one.
    fn before_last(&self) -> Option<u32> {
        let players = self.pawns.len();
        self.last_rolls[(self.turn + players - 1) % players]
    }

    /// The last roll of any foe, from the player before this one back.
    fn last_foe_roll(&self) -> Option<u32> {
        let players = self.pawns.len();
        (1..players).find_map(|n| self.last_rolls[(self.turn + players - n) % players])
    }

    fn push_foe(&mut self, who: Who, id: u16, targets: &[Who], steps: i64) -> Res {
        let text = format!("move which foe {}?", steps.abs());
        if let Some(f) = self.pick(who, id, &text, targets, false)? {
            self.hop((who, id), f, steps, false)?;
        }
        Ok(())
    }

    fn start_is_free(&self, who: Who) -> bool {
        self.on_cell(self.start(who.0)).len() < SQUARE_CAPACITY
    }

    fn pick_team(&mut self, who: Who, id: u16) -> Res<Option<usize>> {
        let teams: Vec<usize> = self.others(who.0).collect();
        let labels: Vec<String> = teams.iter().map(|t| format!("Player {}", t + 1)).collect();
        let i = self.pick_label(who, id, "which player?", &labels)?;
        Ok(teams.get(i).copied())
    }

    /// A pass that does not end on a pawn duels every foe it crosses, plainly.
    /// true if it gets there.
    fn gauntlet(&mut self, who: Who, from: usize, to: usize, value: u32) -> Res<bool> {
        let (ahead, back) = (self.dist(from, to), self.dist(to, from));
        let foes = |way: i64, reach: usize| -> Vec<Who> {
            (1..reach as i64)
                .flat_map(|n| self.on_cell(self.shift(from, n * way)))
                .filter(|p| p.0 != who.0)
                .collect()
        };
        let mut ways = Vec::new();
        for (way, reach) in [(1, ahead), (-1, back)] {
            if reach <= value as usize {
                ways.push(foes(way, reach));
            }
        }
        let foes = ways.into_iter().min_by_key(Vec::len).unwrap_or_default();
        for foe in foes {
            self.dueled = true;
            let (ours, theirs) = (self.die()?, self.die()?);
            let player = foe.0 + 1;
            if theirs >= ours {
                self.news
                    .push(format!("lost the duel {ours}–{theirs} to player {player}"));
                return Ok(false);
            }
            self.news.push(format!(
                "won the duel {ours}–{theirs} against player {player}"
            ));
        }
        Ok(true)
    }

    /// Empty safe squares a pass reaches.
    fn drop_cells(&self, who: Who, value: u32) -> Vec<usize> {
        let mut cells = self.safe_near(who, value as usize);
        cells.retain(|&c| self.on_cell(c).is_empty());
        cells
    }

    fn safe_near(&self, who: Who, reach: usize) -> Vec<usize> {
        (0..self.ring())
            .filter(|&c| self.is_safe(c) && self.near_cell(who, c, reach))
            .collect()
    }

    /// Empty squares that are not safe, nor next to a safe one.
    fn spots(&self) -> Vec<usize> {
        (0..self.ring())
            .filter(|&c| {
                self.on_cell(c).is_empty() && !(-1..=1).any(|n| self.is_safe(self.shift(c, n)))
            })
            .collect()
    }

    /// Where a marker can go.
    fn token_cells(&self, who: Who, id: u16) -> Vec<usize> {
        let taken = |c: usize| {
            self.tokens
                .iter()
                .any(|t| t.cell == c && (t.ability, t.by) != (id, who))
        };
        let twin = |c: usize| [931, 945].contains(&id) && self.tokens.iter().any(|t| t.cell == c);
        (0..self.ring())
            .filter(|&c| {
                !taken(c)
                    && !twin(c)
                    && self.on_cell(c).is_empty()
                    && !(id == 934 && self.is_safe(c))
            })
            .collect()
    }

    fn can_shift_barrier(&self, who: Who, way: i64) -> bool {
        self.cell(who).is_some_and(|c| {
            let next = self.shift(c, way);
            self.on_cell(next).is_empty() && self.can_stop(who, next)
        })
    }

    /// true if foe abilities cannot touch a team's abilities.
    fn keeps_kits(&self, player: usize) -> bool {
        self.on(989).iter().any(|w| w.0 == player)
    }

    /// A pawn has another ability until the end of the turn.
    fn borrow_ability(&mut self, who: Who, ability: u16) {
        let mut kit = self.kit(who).to_vec();
        if !kit.contains(&ability) {
            kit.push(ability);
            self.set_kit(who, kit);
            self.spent.remove(&(who, ability));
            self.loans.push((who, ability));
        }
    }

    /// What was borrowed goes back.
    pub(super) fn return_loans(&mut self) {
        for (who, ability) in std::mem::take(&mut self.loans) {
            let mut kit = self.kit(who).to_vec();
            kit.retain(|&id| id != ability);
            self.set_kit(who, kit);
        }
    }

    fn swap_kits(&mut self, a: Who, b: Who) {
        let (kit_a, kit_b) = (self.kit(a).to_vec(), self.kit(b).to_vec());
        self.set_kit(a, kit_b);
        self.set_kit(b, kit_a);
    }
}

/// The lone foes of the abilities that look at one exact place.
fn lone_or_mate(game: &Match, who: Who, id: u16) -> Vec<Who> {
    let mut foes = game.foes(who.0);
    foes.retain(|&f| {
        if [184, 846].contains(&id) {
            // The other pawn on its square.
            game.with(f, who) && game.on_safe(who)
        } else {
            game.is_lone(f)
        }
    });
    foes
}
