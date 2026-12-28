//! The abilities a player starts, with a roll, with a bonus or for free.
//!
//! [`Match::uses_of`] says which are possible, [`Match::do_use`] does them.

use super::*;

/// Abilities that take the roll, or change it.
const WITH_ROLL: &[u16] = &[
    0, 26, 42, 47, 48, 51, 55, 92, 99, 100, 102, 103, 104, 108, 116, 132, 164, 236, 305, 362, 365,
    414, 421, 521, 534, 691, 706, 764, 854, 893, 899, 931, 932, 933, 934, 936, 938, 939, 946, 949,
    950,
];
/// The one more that does not fit above, by its number.
const CATAPULT: u16 = 952;
/// Those that only change the roll: it is still there after them.
const CHANGES_ROLL: &[u16] = &[42, 92, 99, 100, 108, 132, 691, 706, 764];
/// Those that take a bonus instead of a roll.
const WITH_BONUS: &[u16] = &[236];
/// Every other one, for free or for points.
const FREE: &[u16] = &[
    62, 68, 83, 147, 197, 292, 293, 297, 301, 311, 323, 334, 339, 397, 402, 430, 441, 445, 450,
    463, 481, 510, 595, 680, 765, 767, 769, 771, 772, 773, 774, 776, 777, 780, 785, 786, 823, 824,
    921, 925, 928, 944, 975,
];
const FREE_META: &[u16] = &[982, 985, 992, 1003];
/// Kept rolls, used later for free.
const KEPT: &[u16] = &[414, 521];

/// What a paid ability costs.
fn price(id: u16) -> u32 {
    match id {
        339 | 764 | 769 | 777 | 785 => 2,
        767 | 772 | 773 | 774 | 786 => 3,
        771 => 4,
        765 | 776 | 780 => 5,
        _ => 0,
    }
}

impl Match {
    /// true if an ability is used without the roll.
    pub(super) fn is_free(&self, id: u16) -> bool {
        let kept = KEPT.contains(&id) && self.of(self.turn).any(|w| self.var(w, id) > 0);
        kept || !(WITH_ROLL.contains(&id) || id == CATAPULT)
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
                let five = value == SPAWN_ROLL && self.can_exit(who);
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
            62 | 297 | 925 | 1003 => foes(any),
            48 | 771 => lone(foes(6)),
            83 | 769 => lone(foes(3)),
            103 | 197 | 893 | 899 | 776 => lone(foes(any)),
            102 => foes(6),
            985 => foes(0),
            47 | 305 | 421 => self.allies(who),
            116 | 430 | 992 => self.allies(who),
            463 => allies(3),
            365 => self.of(who.0).filter(|&p| p != who).collect(),
            773 | 774 | 777 => allies(6),
            785 => self.allies(who),
            854 => allies(6),
            975 => {
                let mut near = foes(6);
                near.extend(allies(6));
                near
            }
            780 => self.homebodies(who.0),
            _ => Vec::new(),
        };
        let v = value as usize;
        let shut = |p: Who| self.under(Kind::Shield, p);
        pawns.retain(|&p| {
            let ahead = self.ahead(who, p).unwrap_or(0);
            match id {
                47 => ahead > 0 && self.gap_of(who, p) <= v,
                48 => !self.is_loaded(p),
                83 => ahead > 1 || self.gap_of(who, p) > 1,
                102 | 365 => self.points(p) > 0,
                103 => {
                    self.gap_of(who, p) <= v
                        && !self.is_loaded(p)
                        && !self.on_safe(p)
                        && !self.on_safe(who)
                }
                116 | 305 => !self.has_key(p) && (id == 116 || self.on_safe(p)),
                197 => !self.is_loaded(p) && self.cell(p) != Some(self.start(p.0)),
                421 => ahead > 0 && self.gap_of(who, p) <= v && self.can_donate(who, p),
                774 => !self.with(p, who),
                776 => ahead == 1 && !shut(p),
                777 => !self.has_key(p),
                785 => self.can_hop(p, 2),
                854 => ahead > 0 && ahead <= 6 && self.is_lone(p),
                893 => self.gap_of(who, p) == v && !self.on_safe(p) && !shut(p),
                899 => self.ahead(p, who) == Some(1) && !self.on_safe(p) && !shut(p),
                780 => self.can_exit(p),
                297 => !self.under(Kind::Marked, p),
                975 | 992 | 985 | 1003 => {
                    let lendable =
                        |&id: &u16| id != 975 && catalog::get(id).limit != Some(Limit::Game);
                    !self.kit(p).is_empty() && (id != 975 || self.kit(p).iter().any(lendable))
                }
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
                let inside = self.of(team).filter(|&p| self.inside(p)).count();
                return self.inside(who) && inside >= 2 && value >= 2;
            }
            706 => return self.inside(who) && self.var(who, 706) != i64::from(self.turns[team]),
            147 | 982 => return !before || first,
            824 => return on,
            _ if !on => return false,
            _ => {}
        }
        let empty = |n: i64| {
            self.cell(who)
                .map(|c| self.shift(c, n))
                .is_some_and(|c| self.on_cell(c).is_empty())
        };
        match id {
            55 | 164 => self.var(who, id) == 0 && !self.under(Kind::Shield, who),
            26 => value == SPAWN_ROLL && !self.homebodies(team).is_empty() && !key,
            42 => value >= 2 && !self.allies(who).is_empty(),
            51 => six && self.held.is_none(),
            92 => value != AGAIN_ROLL,
            99 => value >= 2,
            100 | 104 | 764 => true,
            108 => value <= 6,
            132 => self.var(who, 132) == 0,
            48 | 47 | 103 | 893 | 899 | 102 | 854 | 421 | 365 => {
                let when = match id {
                    854 => self.is_rear(who),
                    365 => !key && !self.team_key(team),
                    421 => self.points(who) > 0,
                    _ => true,
                };
                when && !self.targets(who, id, value).is_empty()
            }
            305 => value == 1 && !key && !self.targets(who, id, value).is_empty(),
            116 => value == AGAIN_ROLL && !key && !self.targets(who, id, value).is_empty(),
            236 => self.bonus.is_some_and(|b| b.capture) && value >= 20,
            362 => {
                let back = moves::Way::hop(true, false);
                self.can_bank(who)
                    && self
                        .route(who, i64::from(value), back)
                        .is_some_and(|p| self.can_end(&p))
            }
            414 => {
                if value > 0 {
                    self.team_key(team) && self.var(who, id) == 0
                } else {
                    !self.team_key(team) && self.team_on(team).iter().any(|&p| self.can_bank(p))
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
            931..=952 if id != 944 => !self.token_cells(who, id).is_empty(),
            // The free ones.
            595 => before && key && !self.allies(who).is_empty(),
            68 | 928 => !self.foes(team).is_empty() && (id == 68 || self.is_last(team)),
            62 | 83 | 197 | 297 | 771 | 769 | 773 | 774 | 776 | 777 | 780 | 785 | 975 | 985
            | 992 | 1003 => !self.targets(who, id, 0).is_empty(),
            925 => self.foes(team).len() >= 2,
            292 => !self.spots().is_empty(),
            293 => !self.safe_near(who, 6).is_empty(),
            301 | 311 => true,
            323 => {
                self.in_barrier(who)
                    && (self.can_shift_barrier(who, 1) || self.can_shift_barrier(who, -1))
            }
            334 => empty(1) || empty(-1),
            339 => self.can_hop(who, 1),
            397 | 680 => true,
            402 => key && first,
            430 => self.var(who, 430) == 0 && !self.allies(who).is_empty(),
            441 => key,
            450 => self.points(who) > 0 && (empty(1) || empty(-1)),
            445 | 481 => carrier.is_some_and(|c| c != who && self.cell(c).is_some()),
            463 => key && !self.targets(who, id, 0).is_empty(),
            510 => {
                key && self
                    .allies(who)
                    .iter()
                    .any(|&a| self.throw_from(who, a, 1).is_some())
            }
            765 => matches!(self.stage, Stage::Spend { .. } | Stage::End),
            767 => !self.under(Kind::Shield, who),
            772 => self
                .cell(who)
                .and_then(|c| self.next_safe(c, -1))
                .is_some_and(|c| self.has_room(who, c)),
            786 => carrier.is_some_and(|c| self.can_hop(c, 2)),
            823 => {
                !self.tokens.iter().any(|t| t.ability == 823 && t.by == who) && !self.team_key(team)
            }
            921 => self.allies(who).iter().any(|&a| self.can_hop(a, 3)),
            944 => !self.tokens.is_empty(),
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
        if ![414, 521, 595].contains(&id) {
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
            42 | 99 | 691 => {
                let numbers: Vec<u32> = (1..value).collect();
                let n = self.pick_number(who, id, "how much of it goes first?", &numbers)?;
                let other = if id == 99 {
                    Some(who)
                } else {
                    let mut others: Vec<Who> = self.of(team).filter(|&p| p != who).collect();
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
            55 | 164 => self.set(who, id, i64::from(value)),
            414 if !self.is_free(id) => self.set(who, id, i64::from(value)),
            521 if !self.is_free(id) => self.set(who, id, i64::from(value)),
            414 => {
                let kept = self.var(who, id) as u32;
                let mut pawns = self.team_on(team);
                pawns.retain(|&p| self.can_bank(p));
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
                    self.set(who, id, self.code(to));
                    match self.throw_from(who, to, n) {
                        Some(throw) => self.throw_key(throw)?,
                        None => self.news.push(format!("rolled {n}, too short to pass")),
                    }
                    self.set(who, id, 0);
                    self.after_action()?;
                }
            }
            780 => {
                if let Some(p) = self.pick(who, id, "who comes out?", &targets, false)? {
                    self.come_out(p, false)?;
                }
            }
            236 => self.extra.extend([false; 2]),
            26 => {
                let cell = self.cell(who);
                self.send_home(who);
                let mut others = self.homebodies(team);
                others.retain(|&p| p != who);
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
                    self.swap_places(who, p);
                }
            }
            481 => {
                if let Some(c) = self.carrier_of(team) {
                    self.swap_places(who, c);
                }
            }
            854 => {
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
            767 => self.shield(who, id),
            777 => {
                if let Some(p) = self.pick(who, id, "protect whom?", &targets, false)? {
                    self.shield(p, id);
                }
            }
            // Foes that move.
            48 => self.push_foe(who, id, &targets, -i64::from(value))?,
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
                    self.swap_places(who, f);
                }
            }
            925 => {
                let mut foes = self.foes(team);
                if let Some(a) = self.pick(who, id, "swap which foe?", &foes, false)? {
                    foes.retain(|&f| f != a);
                    if let Some(b) = self.pick(who, id, "with which one?", &foes, false)? {
                        self.swap_places(a, b);
                    }
                }
            }
            197 => {
                if let Some(f) = self.pick(who, id, "send back whom?", &targets, false)? {
                    if self.start_is_free(f) {
                        self.jump_to(f, 0, false)?;
                    }
                }
            }
            // Foes that go home.
            776 | 893 | 899 => {
                if let Some(f) = self.pick(who, id, "capture whom?", &targets, false)? {
                    self.strike(f)?;
                }
            }
            771 => {
                if let Some(f) = self.pick(who, id, "stop whom?", &targets, false)? {
                    self.stun(who, id, f);
                }
            }
            147 | 397 | 680 => {
                if let Some(foe) = self.pick_team(who, id)? {
                    match id {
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
            297 => {
                if let Some(f) = self.pick(who, id, "mark whom?", &targets, false)? {
                    self.affect(Kind::Marked, f, who, id, End::Never);
                }
            }
            765 => {
                self.extra.push(false);
                if self.stage == Stage::End {
                    self.next_roll();
                }
            }
            // Points.
            102 => {
                if let Some(f) = self.pick(who, id, "take points from whom?", &targets, false)? {
                    self.pay(f, 3);
                }
            }
            365 => {
                if let Some(a) = self.pick(who, id, "whose points?", &targets, false)? {
                    let numbers: Vec<u32> = (1..=self.points(a).min(3)).rev().collect();
                    let n = self.pick_number(who, id, "how many?", &numbers)?;
                    self.donate(a, who, Some(n))?;
                }
            }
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
                    self.set(who, id, self.code(a));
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
            402 => {
                self.lose_key(who)?;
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
            445 => {
                if let Some(c) = self.carrier_of(team) {
                    self.move_key(c, who)?;
                }
            }
            510 => {
                self.offer_throw(who, 1, id, None)?;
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
                        self.lose_key(who)?;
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
            931..=952 if id != 944 => {
                if id == 946 {
                    // Its limit is for the rolls.
                    self.spent.remove(&(who, id));
                }
                self.tokens.retain(|t| t.ability != id || t.by != who);
                let many = if id == 931 { 2 } else { 1 };
                for _ in 0..many {
                    let cells = self.token_cells(who, id);
                    let text = "where does the marker go?";
                    if let Some(c) = self.pick_cell(who, id, text, &cells)? {
                        self.mark(who, id, c, 0, None);
                    }
                }
            }
            944 => {
                let labels: Vec<String> = self
                    .tokens
                    .iter()
                    .map(|t| format!("{}: {}", t.name(), self.cell_name(t.cell)))
                    .collect();
                let i = self.pick_label(who, id, "which marker?", &labels)?;
                if i < self.tokens.len() {
                    self.tokens.remove(i);
                }
            }
            // Abilities.
            975 | 992 => {
                if let Some(p) = self.pick(who, id, "whose ability?", &targets, false)? {
                    let mut kit = self.kit(p).to_vec();
                    kit.retain(|&x| {
                        ![975, 992].contains(&x)
                            && (id != 975 || catalog::get(x).limit != Some(Limit::Game))
                    });
                    if let Some(&ability) = kit.first() {
                        self.borrow_ability(who, ability);
                    }
                }
            }
            982 => {
                let mut team: Vec<Who> = self.of(team).collect();
                if let Some(a) = self.pick(who, id, "swap whose ability?", &team, false)? {
                    team.retain(|&p| p != a);
                    if let Some(b) = self.pick(who, id, "with whose?", &team, false)? {
                        self.swap_kits(a, b);
                    }
                }
            }
            985 => {
                if let Some(p) = self.pick(who, id, "swap abilities with whom?", &targets, false)? {
                    self.swap_kits(who, p);
                }
            }
            1003 => {
                if let Some(f) = self.pick(who, id, "disarm whom?", &targets, false)? {
                    let end = self.next_turn(f.0);
                    self.affect(Kind::Mute, f, who, id, end);
                    self.affect(Kind::Mute, f, who, id, End::Now);
                }
            }
            _ => {}
        }
        Ok(!CHANGES_ROLL.contains(&id))
    }

    /// Brings a pawn out with a roll that is not a forced 5.
    fn exit_with(&mut self, who: Who, value: u32) -> Res {
        let by = if value == SPAWN_ROLL {
            None
        } else {
            self.exit_by(who, value)
        };
        self.come_out(who, false)?;
        let Some((w, id)) = by else { return Ok(()) };
        self.fire(w, id);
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
        let twin = |c: usize| id == 931 && self.tokens.iter().any(|t| t.cell == c);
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
