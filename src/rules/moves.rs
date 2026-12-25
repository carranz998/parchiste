//! Moving pawns: how far, along which squares, and what happens on the way.

use super::capture::Reply;
use super::*;

/// A move that could be made.
#[derive(Clone, Debug)]
pub(super) struct Plan {
    pub who: Who,
    pub from: usize,
    pub to: usize,
    /// Every place from the first step to `to`.
    pub path: Vec<usize>,
    /// The roll it spends, or 0.
    pub roll: u32,
    pub bonus: bool,
    pub back: bool,
    /// It captures who it lands on.
    pub capture: bool,
    /// It spends a roll or a bonus, and is not the effect of an ability.
    pub main: bool,
    /// The ability that makes it possible, or 0.
    pub by: u16,
    /// Every ability that changes it.
    pub used: Vec<(Who, u16)>,
    /// A foe it captures without landing on it.
    pub over: Option<Who>,
    /// Steps it could not walk.
    pub rest: usize,
}

/// How to walk.
#[derive(Clone, Debug)]
pub(super) struct Way {
    pub roll: u32,
    pub bonus: bool,
    pub back: bool,
    pub capture: bool,
    pub main: bool,
    /// Barriers do not stop it.
    pub through: bool,
    /// The gate is open for it.
    pub open: bool,
    /// It stops before a barrier, or at the goal, with steps left.
    pub short: bool,
    pub used: Vec<(Who, u16)>,
}

impl Way {
    /// For a move that is the effect of an ability.
    pub fn hop(back: bool, capture: bool) -> Self {
        Self {
            roll: 0,
            bonus: false,
            back,
            capture,
            main: false,
            through: false,
            open: false,
            short: false,
            used: Vec::new(),
        }
    }
}

impl Match {
    /// The pawn whose roll has to be used first.
    pub(super) fn goes_first(&self) -> Option<usize> {
        let first =
            self.memory.rolls == 1 && matches!(self.stage, Stage::Spend { bonus: false, .. });
        let mut pawns = self.on(107);
        pawns.retain(|w| first && w.0 == self.turn);
        pawns.first().map(|w| w.1)
    }

    /// true if a roll or a bonus can move a pawn at all.
    fn can_move(&self, who: Who, value: u32, bonus: bool) -> bool {
        let bound = who.0 == self.turn && self.is_bound(who, Only::Move);
        let kept = self
            .bonus
            .is_some_and(|b| bonus && b.own && b.earner != who.1);
        let ban = |&w: &Who| w.0 != who.0 && self.near(w, who, 6);
        // On a safe square with a bouncer.
        let held = value < 4
            && self.on_safe(who)
            && self
                .on(308)
                .iter()
                .any(|&w| w.0 != who.0 && self.with(w, who));
        let free = self.is_proof(who) || self.has(who, 66);
        !(bound
            || kept
            || self.under(Kind::NoMove, who)
            || (self.has(who, 69) && !bonus)
            || (self.has(who, 351) && self.points(who) > 0)
            || (self.var(who, 59) == i64::from(self.turns[who.0]) && self.own(who, 59))
            || (value == AGAIN_ROLL && !bonus && self.has(who, 96))
            || (held && !free)
            || (bonus && !free && self.on(226).iter().any(ban)))
    }

    /// The steps a roll or a bonus is worth to a pawn, whether it can capture
    /// with them, and why.
    fn stride(&self, who: Who, value: u32, bonus: bool) -> (i64, bool, Vec<(Who, u16)>) {
        let mut n = i64::from(if bonus {
            value
        } else {
            self.roll_worth(who.0, value)
        });
        let mut capture = true;
        let mut used = Vec::new();
        let has = |id| self.has(who, id);
        let Some(cell) = self.cell(who) else {
            // In the hallway.
            if !bonus {
                if n <= 2 && self.own(who, 695) {
                    n = 3;
                    used.push((who, 695));
                }
                if self.own(who, 687) {
                    n *= 2;
                    used.push((who, 687));
                }
                let slow = |w: &&Who| w.0 != who.0 && self.is_leading(who.0) && !self.is_proof(who);
                if let Some(&w) = self.any(741).iter().find(slow) {
                    n = (n - 1).max(1);
                    used.push((w, 741));
                }
            }
            return (n, true, used);
        };
        if bonus {
            let mut add = |w: Who, id: u16, k: i64| {
                n += self.amp(w, k);
                used.push((w, id));
            };
            if has(228) {
                add(who, 228, 2);
            }
            if has(63) {
                add(who, 63, 1);
            }
            return (n, true, used);
        }
        // The faces that are worth something else.
        let key = self.has_key(who);
        if let Some((id, worth)) = [
            (86, n == 6, 7),
            (850, n == 1 && self.is_first(who), 3),
            (43, n <= 2, n * 2),
            (852, n <= 2 && self.is_rear(who), n * 2),
            (461, n <= 3 && key, n * 2),
        ]
        .into_iter()
        .find_map(|(id, when, worth)| (when && has(id)).then_some((id, worth)))
        {
            n = worth;
            used.push((who, id));
        }
        // What doubles it, and what halves it.
        let on_catapult = self
            .tokens
            .iter()
            .find(|t| t.ability == 952 && t.cell == cell && t.by.0 == who.0);
        for (id, when, quiet) in [
            (60, true, true),
            (23, self.var(who, 23) == 1, true),
            (926, self.homes(who.0) >= 2, true),
            (927, self.foe_finishing(who.0), true),
            (145, self.var(who, 145) == 1, false),
        ] {
            if when && has(id) {
                n *= 2;
                capture &= !quiet;
                used.push((who, id));
            }
        }
        if let Some(token) = on_catapult {
            n *= 2;
            capture = false;
            used.push((token.by, 952));
        }
        for (id, when) in [(65, true), (31, self.var(who, 31) == 1)] {
            if when && has(id) {
                n = (n + 1) / 2;
                used.push((who, id));
            }
        }
        let glide = has(66) || self.is_proof(who);
        if let Some(by) = self.decode(self.var(who, 84)).filter(|_| !glide) {
            n = (n + 1) / 2;
            used.push((by, 84));
        }
        // What adds to it.
        let team_key = self.team_key(who.0);
        let segment = self.dist(self.start(who.0), cell) < self.ring() / self.pawns.len();
        let behind = |a: &Who| self.ahead(who, *a) == Some(1);
        let tokens = self.var(who, 277).min(3);
        let homes = self.homes(who.0) as i64;
        let foe_behind = self
            .foes(who.0)
            .iter()
            .any(|&f| self.ahead(f, who).is_some_and(|d| d > 0 && d <= 6));
        let own: [(u16, bool, i64, bool); 30] = [
            (63, true, 1, false),
            (74, self.dist(cell, self.gate(who.0)) <= 10, 1, false),
            (107, self.memory.rolls == 1, 1, false),
            (115, self.var(who, 115) == 1, 2, false),
            (135, value % 2 == 1, 1, false),
            (140, self.var(who, 140) == i64::from(value), 2, false),
            (142, self.var(who, 142) == 3, 2, false),
            (146, true, 1, false),
            (277, tokens > 0, tokens, false),
            (300, self.is_safe(cell), 2, true),
            (333, self.in_barrier(who), 2, true),
            (406, team_key && !key, 1, false),
            (416, !team_key, 1, false),
            (466, key, 2, false),
            (482, key && !foe_behind, 2, true),
            (756, !self.is_loaded(who), 1, true),
            (827, self.points(who) > 0, 1, false),
            (829, self.is_alone(who, 3), 1, true),
            (856, self.homes(who.0) == self.pawn_count() - 1, 2, true),
            (857, cell == self.start(who.0), 2, true),
            (911, segment, 2, false),
            (912, self.is_rear(who), 2, false),
            (913, self.allies(who).iter().any(behind), 2, true),
            (914, homes > 0, homes, false),
            (920, self.homebodies(who.0).is_empty(), 1, false),
            (
                929,
                !self.homebodies(who.0).is_empty(),
                (self.homebodies(who.0).len() as i64).min(2),
                false,
            ),
            (960, self.turns[who.0] <= 3, 1, false),
            (467, key, -1, false),
            (478, key, -1, false),
            (742, self.points(who) > 0, -1, false),
        ];
        for (id, when, k, quiet) in own {
            if when && has(id) {
                n += self.amp(who, k);
                capture &= !quiet;
                used.push((who, id));
            }
        }
        let friends = |id: u16| {
            let mut pawns = self.any(id);
            pawns.retain(|w| w.0 == who.0);
            pawns
        };
        for w in friends(56) {
            if self.with(w, who) {
                n += self.amp(w, 1);
                used.push((w, 56));
            }
        }
        for w in friends(702) {
            if key && self.inside(w) {
                n += self.amp(w, 1);
                used.push((w, 702));
            }
        }
        for w in friends(875) {
            if key && w != who && self.near(w, who, 6) {
                n += self.amp(w, 1);
                capture = false;
                used.push((w, 875));
            }
        }
        for w in friends(916) {
            if self.in_formation(w) && self.near(w, who, 6) && self.in_formation(who) {
                n += self.amp(w, 1);
                capture = false;
                used.push((w, 916));
            }
        }
        if key && !glide {
            for w in self.on(862) {
                if w.0 != who.0 && self.near_cell(w, self.gate(who.0), 6) {
                    n -= self.amp(w, 1);
                    used.push((w, 862));
                }
            }
        }
        if key && has(454) && n > 4 {
            n = 4;
            used.push((who, 454));
        }
        if !glide && self.is_lone(who) {
            for w in self.on(845) {
                if w.0 != who.0 && self.ahead(w, who) == Some(1) && n > 3 {
                    n = 3;
                    used.push((w, 845));
                }
            }
        }
        (n.max(1), capture, used)
    }

    pub(super) fn in_barrier(&self, who: Who) -> bool {
        self.cell(who).is_some_and(|c| self.barrier_on(c).is_some())
    }

    /// true if a square stops a pawn on its way.
    fn is_wall(&self, who: Who, progress: usize, way: &Way, steps: i64) -> bool {
        let pawns = self.pawns_at(who.0, progress, Some(who));
        let real = self.is_barrier(&pawns);
        let Some(cell) = self.board.track_index(who.0, progress) else {
            return real && !way.through;
        };
        let has = |id| self.has(who, id);
        let ally_with = |id: u16, test: &dyn Fn(Who) -> bool| {
            self.any(id).iter().any(|&w| w.0 == who.0 && test(w))
        };
        if real {
            let foes = pawns[0].0 != who.0;
            let fort = foes && pawns.iter().any(|&p| self.has(p, 332));
            let passes = way.through
                || has(329)
                || has(338)
                || self.under(Kind::Through, who)
                || (has(968) && self.round() < 2)
                || (way.bonus && ally_with(221, &|w| self.cell(w).is_some()))
                || (foes && ally_with(326, &|w| self.near_cell(w, cell, 1)))
                || (foes
                    && has(336)
                    && self
                        .on_cell(self.shift(cell, if way.back { -1 } else { 1 }))
                        .iter()
                        .any(|p| p.0 == who.0))
                || (!foes && pawns.iter().any(|&p| self.has(p, 316)));
            return fort || !passes;
        }
        if way.through {
            return false;
        }
        if self
            .tokens
            .iter()
            .any(|t| t.ability == 334 && t.cell == cell)
        {
            return true;
        }
        if has(66) || self.is_proof(who) {
            return false;
        }
        let two_teams =
            |w: Who| self.is_safe(cell) && pawns.iter().any(|p| p.0 != w.0) && pawns.len() == 2;
        let line = |w: Who| {
            self.allies(w).iter().any(|&a| {
                self.next_to(a, w) && (self.cell(a) == Some(cell) || self.cell(w) == Some(cell))
            })
        };
        // Those that stop everyone, then those that only stop foes.
        pawns.iter().any(|&p| {
            self.under(Kind::Wall, p)
                || (self.has(p, 290) && two_teams(p))
                || (self.has(p, 745) && self.points(p) >= 10 && !self.is_safe(cell))
                || (p.0 != who.0
                    && ((self.has(p, 325) && steps <= 2)
                        || (self.has(p, 747)
                            && self.points(p) >= 10
                            && way.roll > 0
                            && way.roll <= 2)
                        || (self.has(p, 459)
                            && self
                                .carrier_of(p.0)
                                .is_some_and(|c| self.ahead(p, c) == Some(1)))))
        }) || self
            .on(318)
            .iter()
            .any(|&w| line(w) && self.near_cell(w, cell, 1))
            || self.on(898).iter().any(|&w| {
                w.0 != who.0
                    && self.in_line(w)
                    && self.near_cell(w, cell, 2)
                    && pawns
                        .iter()
                        .any(|&p| p.0 == w.0 && (p == w || self.in_line(p)))
            })
    }

    /// true if a pawn can go on into its hallway.
    pub(super) fn gate_open(&self, who: Who) -> bool {
        let shut = self.under(Kind::Shut, who)
            || self
                .on(639)
                .iter()
                .any(|&w| w.0 != who.0 && self.cell(w) == Some(self.gate(who.0)));
        self.under(Kind::Open, who) || (self.has_key(who) && (!shut || self.is_proof(who)))
    }

    fn step_back(&self, progress: usize) -> usize {
        progress.checked_sub(1).unwrap_or(self.ring() - 1)
    }

    /// The way of a pawn over some steps, or `None` if it is blocked or past the
    /// goal. It does not look at who is on the last square.
    pub(super) fn route(&self, who: Who, steps: i64, way: Way) -> Option<Plan> {
        let from = self.pawn(who).progress?;
        let (entry, trip) = (self.board.entry_steps(), self.board.trip_length());
        let mut open = way.open || self.gate_open(who);
        let glide = self.has(who, 66) || self.is_proof(who);
        let mut left = steps;
        // More laps find the same squares again.
        let lap = self.ring() as i64;
        if left > 3 * lap && (from <= entry && !open) {
            left = 2 * lap + left % lap;
        }
        let mut plan = Plan {
            who,
            from,
            to: from,
            path: Vec::new(),
            roll: way.roll,
            bonus: way.bonus,
            back: way.back,
            capture: way.capture,
            main: way.main,
            by: 0,
            used: way.used.clone(),
            over: None,
            rest: 0,
        };
        let mut at = from;
        let mut turned = false;
        let extra = |plan: &mut Plan, w: Who, id: u16, k: i64| -> i64 {
            if plan.used.contains(&(w, id)) {
                return 0;
            }
            plan.used.push((w, id));
            self.amp(w, k)
        };
        while left > 0 {
            let next = if way.back || turned {
                Some(self.step_back(at))
            } else {
                if at == entry && !open && !plan.path.is_empty() {
                    let mut gatebound = self.on(235);
                    gatebound.retain(|w| w.0 == who.0);
                    if let (true, Some(&w)) = (way.bonus, gatebound.first()) {
                        plan.used.push((w, 235));
                        break;
                    }
                    if self.has(who, 649) && way.main {
                        left += extra(&mut plan, who, 649, 3);
                        plan.capture = false;
                    }
                }
                self.board.advance(at, 1, open)
            };
            let Some(next) = next else {
                // Past the goal.
                let mut pioneers = self.goal(736);
                pioneers.retain(|w| w.0 == who.0);
                if self.own(who, 683) {
                    plan.used.push((who, 683));
                } else if let Some(&w) = pioneers.first() {
                    plan.used.push((w, 736));
                } else if self.own(who, 685) {
                    plan.used.push((who, 685));
                } else if self.own(who, 684) {
                    plan.used.push((who, 684));
                    turned = true;
                    continue;
                } else if !way.short {
                    return None;
                }
                plan.rest = left as usize;
                break;
            };
            let cell = self.board.track_index(who.0, next);
            let pawns = self.pawns_at(who.0, next, Some(who));
            let mut cost = 1;
            if left > 1 && self.is_wall(who, next, &way, steps) {
                if self.has(who, 313) && self.is_barrier(&pawns) {
                    plan.used.push((who, 313));
                    cost = 3;
                    if left <= 3 {
                        return None;
                    }
                } else if way.short && !plan.path.is_empty() {
                    plan.rest = left as usize;
                    break;
                } else {
                    return None;
                }
            }
            if let (Some(cell), true, false) = (cell, way.main, glide) {
                let stops = |w: &&Who| w.0 != who.0 && self.cell(**w) == Some(cell);
                // A bonus stops before it.
                if let (true, Some(&w)) = (way.bonus && left > 1, self.on(207).iter().find(stops)) {
                    if !plan.path.is_empty() {
                        plan.used.push((w, 207));
                        break;
                    }
                }
                if left > 1 {
                    let turn = i64::from(self.turns.iter().sum::<u32>());
                    if let Some(&w) = self.on(80).iter().find(stops) {
                        if self.var(w, 80) != turn {
                            plan.used.push((w, 80));
                            left = 2;
                        }
                    }
                    if let Some(&w) = self.on(79).iter().find(stops) {
                        left += extra(&mut plan, w, 79, 1);
                    }
                    if let Some(&w) = self.on(49).iter().find(stops) {
                        if !plan.used.contains(&(w, 49)) {
                            plan.used.push((w, 49));
                            left -= 1;
                            if left == 1 && !plan.path.is_empty() {
                                // It would end on its square: it stops behind.
                                break;
                            }
                            if left == 1 {
                                return None;
                            }
                        }
                    }
                }
                let next_to = |w: &&Who| w.0 != who.0 && self.near_cell(**w, cell, 1);
                if let Some(&w) = self.on(879).iter().find(next_to) {
                    if left > 1 && self.cell(w) != Some(cell) {
                        plan.used.push((w, 879));
                        left = 1;
                    }
                }
            }
            if way.main {
                if left > 1 && pawns.iter().any(|p| p.0 == who.0) && self.has(who, 61) {
                    left += extra(&mut plan, who, 61, 2);
                }
                if let (Some(cell), true) = (cell, left > 1) {
                    if self.is_safe(cell) && self.has(who, 67) {
                        left += extra(&mut plan, who, 67, 1);
                    }
                    for &p in &pawns {
                        if p.0 == who.0 && self.has(p, 85) {
                            left += extra(&mut plan, p, 85, 2);
                            plan.capture = false;
                        }
                    }
                }
                if at == entry && next > entry {
                    for w in self.hall(732) {
                        if w.0 == who.0 {
                            left += extra(&mut plan, w, 732, 2);
                        }
                    }
                }
            }
            if at <= entry && next <= entry && !way.back {
                // A foe's sign on the way shuts the gate.
                let sign = |w: &Who| w.0 != who.0 && self.cell(*w) == cell;
                if self.has_key(who) && !glide && self.on(670).iter().any(sign) {
                    open = false;
                }
            }
            plan.path.push(next);
            at = next;
            // Squares that do not count.
            let ally = pawns.iter().any(|p| p.0 == who.0);
            let foe = pawns.iter().any(|p| p.0 != who.0);
            if (ally && self.has(who, 57)) || (foe && self.has(who, 882)) {
                let id = if ally && self.has(who, 57) { 57 } else { 882 };
                if !plan.used.contains(&(who, id)) {
                    plan.used.push((who, id));
                }
                if plan.path.len() < 3 * self.ring() {
                    continue;
                }
            }
            left -= cost;
            if left <= 0 && way.main && ally && next < trip && self.has(who, 72) {
                left = extra(&mut plan, who, 72, 1);
            }
        }
        plan.to = *plan.path.last()?;
        Some(plan)
    }

    /// true if a pawn can end a move on a place, with room for it.
    pub(super) fn can_end(&self, plan: &Plan) -> bool {
        let who = plan.who;
        if plan.to == self.board.trip_length() {
            return true;
        }
        let there = self.pawns_at(who.0, plan.to, Some(who));
        // One of a barrier makes room too, if it is captured.
        let picked = plan.over.is_some_and(|foe| there.contains(&foe));
        let taken = self.victims(plan).len().max(usize::from(picked));
        let cell = self.board.track_index(who.0, plan.to);
        let squeeze = usize::from(
            cell.is_some_and(|c| self.is_safe(c)) && self.has(who, 299) && there.len() == 2,
        );
        if there.len() - taken >= SQUARE_CAPACITY + squeeze {
            return false;
        }
        cell.is_none_or(|cell| self.can_stop(who, cell))
    }

    /// true unless an ability keeps a pawn from ending a move on a square.
    pub(super) fn can_stop(&self, who: Who, cell: usize) -> bool {
        if self.has(who, 63) && self.is_safe(cell) {
            return false;
        }
        if self
            .tokens
            .iter()
            .any(|t| t.ability == 334 && t.cell == cell)
        {
            return false;
        }
        if self.is_proof(who) {
            return true;
        }
        let foe = |id: u16, test: &dyn Fn(Who) -> bool| {
            self.any(id).iter().any(|&w| w.0 != who.0 && test(w))
        };
        let on = |w: Who| self.cell(w) == Some(cell);
        let next = |w: Who| self.near_cell(w, cell, 1) && !on(w);
        let closed = |e: &Effect| e.kind == Kind::Closed && e.who.0 != who.0 && next(e.who);
        !(foe(30, &|w| self.at_home(w) && self.start(w.0) == cell)
            || foe(283, &|w| on(w) && self.is_safe(cell) && !self.is_start(cell))
            || foe(470, &|w| self.has_key(w) && next(w))
            || foe(664, &|w| self.cell(w).is_some() && self.gate(w.0) == cell)
            || foe(808, &|w| self.is_loaded(who) && self.near_cell(w, cell, 2) && !on(w))
            || foe(906, &|w| self.cell(w).is_some_and(|c| self.shift(c, 1) == cell))
            || foe(924, &next)
            || self.effects.iter().any(closed)
            || self
                .tokens
                .iter()
                .any(|t| t.ability == 267 && t.cell == cell && t.by.0 != who.0)
            // Next to it, no foe barrier.
            || foe(337, &|w| next(w) && self.on_cell(cell).iter().any(|&p| p.0 == who.0 && p != who)))
    }

    /// Every way a roll or a bonus can move a pawn. The plain one, if there is
    /// one, comes first.
    pub(super) fn plans(&self, who: Who, value: u32, bonus: bool) -> Vec<Plan> {
        let mut plans = Vec::new();
        let Some(from) = self.pawn(who).progress else {
            return plans;
        };
        if self.at_goal(who) || !self.can_move(who, value, bonus) {
            return plans;
        }
        let (steps, capture, used) = self.stride(who, value, bonus);
        let way = Way {
            roll: if bonus { 0 } else { value },
            bonus,
            back: false,
            capture,
            main: true,
            through: false,
            open: false,
            short: false,
            used,
        };
        let mut add = |plan: Option<Plan>, by: u16, holder: Who| {
            let Some(mut plan) = plan else { return };
            if by != 0 {
                plan.by = by;
                plan.used.push((holder, by));
            }
            let seen = |p: &Plan| p.to == plan.to && (p.by == by || p.by == 0);
            let barred = self.barred.contains(&(who.1, plan.to));
            if !barred && !plans.iter().any(seen) && self.can_end(&plan) {
                plans.push(plan);
            }
        };
        if self.under(Kind::Backward, who) && !bonus {
            let back = Way { back: true, ..way };
            add(self.route(who, steps, back), 0, who);
            return plans;
        }
        let plain = self.route(who, steps, way.clone());
        let blocked = plain.is_none();
        let backward = Way {
            back: true,
            ..way.clone()
        };
        let quiet = Way {
            capture: false,
            ..way.clone()
        };
        let quiet_back = Way {
            capture: false,
            ..backward.clone()
        };
        add(plain.clone(), 0, who);
        let (entry, trip) = (self.board.entry_steps(), self.board.trip_length());
        let own = |id| self.own(who, id);
        let team = |id: u16| {
            let mut pawns = self.any(id);
            pawns.retain(|w| w.0 == who.0);
            pawns
        };
        // Barriers it can only pass once, or for a price.
        if blocked {
            let through = Way {
                through: true,
                ..way.clone()
            };
            let past = self.route(who, steps, through);
            let on = self.cell(who).is_some();
            if own(760) && on && !self.is_loaded(who) {
                add(past.clone(), 760, who);
            }
            if own(766) && self.points(who) >= 3 && on {
                add(past.clone(), 766, who);
            }
            if own(328) && on {
                add(past.clone(), 328, who);
            }
            for w in team(708) {
                if self.inside(w) {
                    add(past.clone(), 708, w);
                }
            }
            for w in self.on(320) {
                if w.0 != who.0 && self.points(who) >= 2 && self.in_barrier(w) {
                    add(past.clone(), 320, w);
                }
            }
            let short = Way {
                short: true,
                ..way.clone()
            };
            let stop = self.route(who, steps, short);
            if own(138) {
                add(stop.clone(), 138, who);
            }
            if own(321) && on {
                add(stop.clone().filter(|p| p.to <= entry), 321, who);
            }
            if own(324) && on {
                let rest = stop.map_or(steps, |p| p.rest as i64 - p.path.len() as i64);
                if rest > 0 {
                    add(self.route(who, rest, quiet_back.clone()), 324, who);
                }
            }
        }
        if bonus {
            if let Some(b) = self.bonus {
                let earner = (who.0, b.earner);
                if b.capture && self.own(earner, 206) {
                    add(self.route(who, steps, backward.clone()), 206, earner);
                }
            }
            for w in team(231) {
                for n in [steps - 1, steps + 1] {
                    add(self.route(who, n, quiet.clone()), 231, w);
                }
            }
            return plans;
        }
        let Some(cell) = self.cell(who) else {
            // In the hallway.
            if own(686) {
                add(self.route(who, 1, way.clone()), 686, who);
            }
            if own(693) {
                for n in 1..steps {
                    add(self.route(who, n, way.clone()), 693, who);
                }
            }
            if value == AGAIN_ROLL && own(688) {
                add(self.route(who, (trip - from) as i64, way.clone()), 688, who);
            }
            return plans;
        };
        let has = |id| self.has(who, id);
        let key = self.has_key(who);
        if has(40) {
            for n in [steps - 1, steps + 1] {
                add(self.route(who, n, quiet.clone()), 40, who);
            }
        }
        if has(188) {
            for n in [steps - 1, steps + 1] {
                let plan = self.route(who, n, way.clone());
                add(plan.filter(|p| !self.victims(p).is_empty()), 188, who);
            }
        }
        for (id, when) in [(41, true), (471, key), (762, !self.is_loaded(who))] {
            if when && has(id) {
                add(self.route(who, steps, quiet_back.clone()), id, who);
            }
        }
        if has(169) {
            let plan = self.route(who, steps, backward.clone());
            add(plan.filter(|p| !self.victims(p).is_empty()), 169, who);
        }
        // To a square, whatever the steps.
        if value == 1 {
            let mut goals = Vec::new();
            if has(46) {
                goals.extend(self.next_safe(cell, 1).map(|c| (46, self.dist(cell, c))));
            }
            if has(671) {
                goals.push((671, self.dist(cell, self.gate(who.0))));
            }
            if has(473) && key {
                let nearest = self
                    .allies(who)
                    .into_iter()
                    .filter_map(|a| self.ahead(who, a));
                goals.extend(nearest.filter(|&d| d > 0).min().map(|d| (473, d)));
            }
            for (id, steps) in goals {
                if steps > 0 && (id == 46 || steps <= 6) {
                    add(self.route(who, steps as i64, way.clone()), id, who);
                }
            }
        }
        // Stopping early.
        if let Some(plain) = plain.as_ref().or(None) {
            for (i, &at) in plain.path.iter().enumerate() {
                let n = i as i64 + 1;
                if n >= steps {
                    break;
                }
                let Some(c) = self.board.track_index(who.0, at) else {
                    continue;
                };
                let there = self.on_cell(c);
                let ally = there.iter().any(|p| p.0 == who.0 && *p != who);
                let stop = |capture| {
                    let way = Way {
                        capture,
                        ..way.clone()
                    };
                    self.route(who, n, way)
                };
                if has(71) {
                    add(stop(true), 71, who);
                } else if value == AGAIN_ROLL && has(114) {
                    add(stop(true), 114, who);
                } else if key && has(474) {
                    add(stop(false), 474, who);
                }
                if has(50) && (ally || self.is_safe(c)) {
                    add(stop(true), 50, who);
                }
                if at == entry && has(650) {
                    add(stop(true), 650, who);
                }
                for &p in &there {
                    if p.0 == who.0 && p != who {
                        if self.is_loaded(who) && self.has(p, 793) {
                            add(stop(true), 793, p);
                        }
                        if self.is_safe(c) && self.has(p, 910) {
                            add(stop(true), 910, p);
                        }
                    }
                }
            }
        }
        // Rolls worth something else.
        if has(64) {
            add(self.route(who, 20, quiet.clone()), 64, who);
        }
        if value == AGAIN_ROLL && has(88) {
            add(self.route(who, 12, way.clone()), 88, who);
        }
        if value == AGAIN_ROLL && has(126) {
            add(self.route(who, 1, way.clone()), 126, who);
        }
        if has(130) && value != 3 {
            add(self.route(who, 3, way.clone()), 130, who);
        }
        if self.var(who, 94) == 1 && has(94) {
            add(self.route(who, steps * 2, way.clone()), 94, who);
        }
        // Capturing foes it goes past.
        let mut past = Vec::new();
        if let Some(plain) = &plain {
            for (i, &at) in plain.path.iter().enumerate().take(plain.path.len() - 1) {
                let Some(c) = self.board.track_index(who.0, at) else {
                    break;
                };
                let there = self.on_cell(c);
                let carrier = there.iter().any(|&p| p.0 != who.0 && self.has_key(p));
                if carrier && i < 6 && has(177) && steps > i as i64 + 1 {
                    add(self.route(who, i as i64 + 1, way.clone()), 177, who);
                }
                if let ([foe], true) = (&there[..], capture) {
                    let open = foe.0 != who.0 && (!self.is_safe(c) || self.has_key(*foe));
                    let mut plan = plain.clone();
                    plan.over = Some(*foe);
                    if open && !self.is_shielded(*foe, &plan) {
                        for (id, when) in [(182, value == AGAIN_ROLL), (183, true)] {
                            if when && has(id) {
                                // A plan of its own, though it ends the same.
                                plan.by = id;
                                plan.used.push((who, id));
                                if self.can_end(&plan) {
                                    past.push(plan.clone());
                                }
                                break;
                            }
                        }
                    }
                }
            }
        }
        plans.extend(past);
        let mut add = |plan: Option<Plan>, by: u16, holder: Who| {
            let Some(mut plan) = plan else { return };
            plan.by = by;
            plan.used.push((holder, by));
            let seen = |p: &Plan| p.to == plan.to && (p.by == by || p.by == 0);
            if !plans.iter().any(seen) && self.can_end(&plan) {
                plans.push(plan);
            }
        };
        // Landing on one of a barrier.
        if let Some(plain) = &plain {
            let there = self.pawns_at(who.0, plain.to, Some(who));
            let foes = self.is_barrier(&there) && there[0].0 != who.0;
            let safe = self
                .board
                .track_index(who.0, plain.to)
                .is_some_and(|c| self.is_safe(c));
            if foes && !safe && !there.iter().any(|&p| self.has(p, 332)) {
                for id in [317, 805] {
                    let mut targets = there.clone();
                    targets.retain(|&p| id == 317 || self.is_loaded(p));
                    if has(id) && !targets.is_empty() {
                        let mut plan = plain.clone();
                        plan.over = targets.first().copied();
                        add(Some(plan), id, who);
                    }
                }
            }
        }
        // Entering the hallway in other ways.
        let gate = self.gate(who.0);
        let inside = |n: usize, back: usize| {
            let mut plan = self.route(who, 1, quiet.clone())?;
            let mut path: Vec<usize> = (0..back).map(|_| 0).collect();
            let mut at = from;
            for place in &mut path {
                at = self.step_back(at);
                *place = at;
            }
            path.extend((1..=n).map(|i| entry + i));
            plan.to = *path.last()?;
            plan.path = path;
            (plan.to <= trip).then_some(plan)
        };
        if key && self.gate_open(who) {
            if has(661) {
                let back = self.dist(gate, cell);
                let steps = steps as usize;
                if back > 0 && steps > back {
                    add(inside(steps - back, back), 661, who);
                } else if back > 0 && steps == back {
                    let mut plan = self.route(who, steps as i64, quiet_back.clone());
                    if let Some(p) = &mut plan {
                        p.to = entry;
                        if let Some(last) = p.path.last_mut() {
                            *last = entry;
                        }
                    }
                    add(plan, 661, who);
                }
            }
            if has(656) && self.gap(cell, gate) == 1 {
                add(inside(steps as usize, 0), 656, who);
            }
        }
        if !self.gate_open(who) {
            let deep = self
                .of(who.0)
                .filter(|&p| self.inside(p) || self.at_goal(p))
                .count();
            // Foes near their gate keep it shut to those without a key.
            let guarded = self
                .on(679)
                .iter()
                .any(|&w| w.0 != who.0 && self.near_cell(w, gate, 6));
            let shut = guarded || self.under(Kind::Shut, who);
            let enter = Way {
                open: true,
                ..way.clone()
            };
            let mut keys = vec![
                (637, who, self.points(who) >= 10),
                (674, who, value == AGAIN_ROLL),
                (678, who, deep >= 2 && from == entry),
                (507, who, self.var(who, 507) >= i64::from(self.turns[who.0])),
            ];
            for w in team(673) {
                let open = self.var(w, 673) >= i64::from(self.turns[who.0]);
                keys.push((673, w, open));
            }
            for (id, w, when) in keys {
                if when && !shut && self.own(w, id) {
                    let plan = self.route(who, steps, enter.clone());
                    add(plan.filter(|p| p.to > entry), id, w);
                }
            }
            // It turns round at the gate.
            let to_gate = entry.saturating_sub(from);
            if has(642) && to_gate > 0 && (to_gate as i64) < steps {
                let rest = steps as usize - to_gate;
                let mut plan = self.route(who, to_gate as i64, quiet.clone());
                if let Some(p) = &mut plan {
                    for i in 1..=rest.min(entry) {
                        p.path.push(entry - i);
                        p.to = entry - i;
                    }
                }
                add(plan, 642, who);
            }
        }
        // Through its hallway at once.
        if value == AGAIN_ROLL && has(682) {
            if let Some(p) = plain.filter(|p| p.to > entry) {
                let mut p = p;
                p.path.extend(p.to + 1..=trip);
                p.to = trip;
                add(Some(p), 682, who);
            }
        }
        plans
    }

    /// Abilities that roll a second die once a pawn is about to move.
    pub(super) fn second_die(&mut self, plan: Plan) -> Res<Plan> {
        let who = plan.who;
        if plan.by != 0 || plan.roll == 0 || self.cell(who).is_none() {
            return Ok(plan);
        }
        let (steps, capture, used) = self.stride(who, plan.roll, false);
        let mut new = steps;
        let mut quiet = !capture;
        let mut by = used;
        if self.has(who, 77) && self.die()? == plan.roll {
            by.push((who, 77));
            new *= 2;
            quiet = true;
        }
        if self.has(who, 75) && self.may(who, 75, "roll a die to move 3 more, or 3 fewer?")? {
            by.push((who, 75));
            let k = self.amp(who, 3);
            new += if self.die()? >= 4 { k } else { -k };
        }
        if new == steps {
            return Ok(plan);
        }
        if new < 1 {
            self.news.push("has no squares left to move".into());
            let from = plan.from;
            return Ok(Plan {
                path: Vec::new(),
                to: from,
                capture: false,
                ..plan
            });
        }
        let way = Way {
            roll: plan.roll,
            bonus: false,
            back: plan.back,
            capture: !quiet,
            main: true,
            through: false,
            open: false,
            short: false,
            used: by,
        };
        let changed = self.route(who, new, way).filter(|p| self.can_end(p));
        // With no way to do it, it moves what it rolled.
        Ok(changed.unwrap_or(plan))
    }

    /// Makes a move and all that comes of it. false if a foe stopped it before
    /// it began.
    pub(super) fn travel(&mut self, plan: Plan) -> Res<bool> {
        self.depth += 1;
        let done = self.walk(plan)?;
        self.depth -= 1;
        Ok(done)
    }

    fn walk(&mut self, mut plan: Plan) -> Res<bool> {
        let who = plan.who;
        let entry = self.board.entry_steps();
        let mates = self.mates(who);
        let neighbours = self.allies_near(who, 1);
        let start = self.cell(who);
        let was_first = self.is_first(who);
        let barrier = self
            .in_barrier(who)
            .then(|| mates.first().copied())
            .flatten();
        // What it costs.
        match plan.by {
            637 => self.pay(who, 10),
            766 => self.pay(who, 3),
            320 => {
                self.pay(who, 2);
                let holder = plan.used.last().map_or(who, |u| u.0);
                self.gain((holder, 320), holder, 2)?;
            }
            328 => {
                self.fire(who, 328);
                self.dueled = true;
                if self.die()? <= self.die()? {
                    self.news.push("lost the duel at the barrier".into());
                    return Ok(true);
                }
            }
            _ => {}
        }
        if plan.from <= entry
            && plan.to > entry
            && self.has_key(who)
            && self.warden(who, &mut plan)?
        {
            return Ok(true);
        }
        for w in self.on(167) {
            if plan.roll > 0 && w.0 != who.0 && self.may(w, 167, "make them undo that move?")? {
                self.fire(w, 167);
                return Ok(false);
            }
        }
        if plan.capture {
            for victim in self.victims(&plan) {
                match self.reply(&mut plan, victim)? {
                    Reply::None => {}
                    Reply::Again => return Ok(false),
                    Reply::Lost => {
                        self.send_home(who);
                        return Ok(true);
                    }
                }
            }
        }
        // The replies can have changed who is there.
        while !plan.path.is_empty() && !self.can_end(&plan) {
            self.shorten(&mut plan);
        }
        for (w, id) in std::mem::take(&mut plan.used) {
            self.fire(w, id);
            match id {
                80 => {
                    let turn = i64::from(self.turns.iter().sum::<u32>());
                    self.set(w, 80, turn);
                }
                84 => self.set(who, 84, 0),
                23 | 31 | 94 | 115 | 142 | 145 => self.set(w, id, 0),
                _ => {}
            }
        }
        if plan.path.is_empty() {
            return Ok(true);
        }
        let victims = if plan.capture {
            self.victims(&plan)
        } else {
            Vec::new()
        };
        self.memory.moved.insert(who.1);
        self.put(who, Some(plan.to), &plan.path);
        for victim in victims {
            self.capture(&plan, victim)?;
        }
        if let Some(foe) = plan.over {
            self.capture(&plan, foe)?;
        }
        if plan.main {
            self.passed(&plan)?;
        }
        if plan.from <= entry && plan.to > entry {
            self.entered(who, &plan)?;
        }
        if self.at_goal(who) {
            self.arrived(who, &plan)?;
        } else if self.cell(who).is_some() && self.pawn(who).progress == Some(plan.to) {
            self.landed(who, Some(&plan))?;
        }
        if plan.main {
            self.followed(&plan, start, &mates, &neighbours, was_first, barrier)?;
        }
        Ok(true)
    }

    /// Makes a move one square shorter, so that it captures nothing.
    pub(super) fn shorten(&self, plan: &mut Plan) {
        plan.path.pop();
        plan.to = plan.path.last().copied().unwrap_or(plan.from);
        plan.capture = false;
    }

    /// What a move does to the pawns it goes past, and they to it.
    fn passed(&mut self, plan: &Plan) -> Res {
        let who = plan.who;
        let cells: Vec<usize> = plan.path[..plan.path.len() - 1]
            .iter()
            .filter_map(|&p| self.board.track_index(who.0, p))
            .collect();
        let mut pawns: Vec<Who> = Vec::new();
        for &c in &cells {
            for p in self.on_cell(c) {
                if p != who && !pawns.contains(&p) {
                    pawns.push(p);
                }
            }
        }
        for &c in &cells {
            for t in self.tokens.clone() {
                if t.ability == 936 && t.cell == c && t.by.0 == who.0 {
                    self.fire(t.by, 936);
                    self.gain((t.by, 936), who, 1)?;
                }
            }
        }
        let carrier = self.has_key(who);
        for w in self.den(17) {
            let past = cells.contains(&self.start(w.0));
            if carrier && w.0 != who.0 && past && self.has_key(who) && self.hit(w, 17, who)? {
                self.fire(w, 17);
                self.dueled = true;
                if self.die()? > self.die()? {
                    self.lose_key(who, Some(w), 0)?;
                }
            }
        }
        for p in pawns {
            if self.cell(p).is_none() {
                continue;
            }
            if p.0 == who.0 {
                if self.has(p, 45) {
                    self.fire(p, 45);
                    self.hop((p, 45), p, 1, false)?;
                }
                if self.has(p, 907) {
                    self.offer((p, 907), p, 1)?;
                }
                if self.has(who, 907) {
                    self.offer((who, 907), p, 1)?;
                }
                if self.has(p, 918) && !self.has_key(who) {
                    self.fire(p, 918);
                    self.shield(who, 918);
                }
                for (w, id) in [(who, 417), (p, 417)] {
                    if self.has(w, id) {
                        self.swap_points(w, id, who, p)?;
                    }
                }
                if self.has_key(who)
                    && self.has(who, 434)
                    && self.may(who, 434, "hand over the key?")?
                {
                    self.fire(who, 434);
                    self.hand_over(who, p)?;
                }
                continue;
            }
            if self.has(who, 341) && self.points(p) > 0 && !self.is_proof(p) {
                self.fire(who, 341);
                let taken = self.lose((who, 341), p, 1)?;
                self.gain((who, 341), who, taken)?;
            }
            if self.has(who, 363) {
                self.fire(who, 363);
                self.gain((who, 363), who, 1)?;
            }
            if self.has(who, 52) && self.is_lone(p) && !self.on_safe(p) {
                self.fire(who, 52);
                self.hop((who, 52), p, -1, false)?;
            }
            if self.has(p, 70) {
                self.offer((p, 70), p, 2)?;
            }
            if self.has(p, 151) && self.on_safe(who) {
                if let Some(cell) = self.cell(who) {
                    if self.has_room(p, cell)
                        && self.may(p, 151, "follow it to that safe square?")?
                    {
                        self.fire(p, 151);
                        self.jump(p, cell, false)?;
                    }
                }
            }
            if self.has(p, 95) && plan.roll == AGAIN_ROLL && self.encore && self.hit(p, 95, who)? {
                self.fire(p, 95);
                self.encore = false;
            }
            if self.has(p, 826) && self.points(who) > 0 && !self.is_proof(who) {
                self.fire(p, 826);
                self.lose((p, 826), who, 2)?;
            }
        }
        // Past its own gate, for another lap.
        let entry = self.board.entry_steps();
        let gate = !plan.back
            && plan.from <= entry
            && plan.path[..plan.path.len() - 1].contains(&entry)
            && plan.to <= entry;
        if gate && !self.has_key(who) && self.cell(who).is_some() {
            if self.has(who, 641) {
                self.fire(who, 641);
                self.gain((who, 641), who, 2)?;
            }
            if self.has(who, 665) {
                self.fire(who, 665);
                self.shield(who, 665);
            }
            if let (true, Some(c)) = (self.has(who, 666), self.carrier_of(who.0)) {
                if self.cell(c).is_some() && self.may(who, 666, "swap places with your carrier?")? {
                    self.fire(who, 666);
                    self.swap_places(who, 666, who, c)?;
                }
            }
        }
        Ok(())
    }

    /// What follows a move: more steps for it or for its allies.
    fn followed(
        &mut self,
        plan: &Plan,
        start: Option<usize>,
        mates: &[Who],
        neighbours: &[Who],
        was_first: bool,
        barrier: Option<Who>,
    ) -> Res {
        let who = plan.who;
        let steps = plan.path.len() as i64;
        let to = self.cell(who);
        if let (Some(start), Some(to)) = (start, to) {
            if self.has(who, 44) && start != to {
                let mates: Vec<Who> = mates
                    .iter()
                    .copied()
                    .filter(|&m| self.cell(m) == Some(start))
                    .collect();
                if self.has_room(who, to) && self.on_cell(to).len() < SQUARE_CAPACITY {
                    if let Some(m) = self.pick(who, 44, "who rides along?", &mates, true)? {
                        self.fire(who, 44);
                        self.jump(m, to, false)?;
                    }
                }
            }
            if self.has(who, 908) && steps >= 2 {
                for &m in mates {
                    if self.has(who, 908) && self.cell(m) == Some(start) {
                        self.offer((who, 908), m, steps / 2)?;
                    }
                }
            }
        }
        for &n in neighbours {
            if self.cell(n).is_none() || self.next_to(n, who) {
                continue;
            }
            if self.has(who, 836) {
                self.offer((who, 836), n, 1)?;
            }
            if let (true, Some(start)) = (self.has(n, 900), start) {
                if self.has_room(n, start) && self.may(n, 900, "move onto the square it left?")? {
                    self.fire(n, 900);
                    self.jump(n, start, false)?;
                }
            }
        }
        if let Some(left) = barrier {
            if self.has(who, 322) && self.cell(left).is_some() && !self.with(left, who) {
                self.fire(who, 322);
                self.affect(Kind::Wall, left, who, 322, End::Start(who.0));
            }
        }
        if self.has_key(who) {
            for w in self.on(874) {
                if w.0 == who.0 && w != who {
                    self.offer((w, 874), w, steps)?;
                }
            }
        }
        for w in self.on(915) {
            let friend = self.decode(self.var(w, 915));
            if w == who {
                if let Some(f) = friend.filter(|&f| self.cell(f).is_some()) {
                    self.offer((w, 915), f, 1)?;
                }
            } else if friend == Some(who) {
                self.offer((w, 915), w, 1)?;
            }
        }
        if was_first && self.has(who, 897) {
            let last = self
                .allies(who)
                .into_iter()
                .min_by_key(|&a| self.pawn(a).progress);
            if let Some(last) = last {
                self.offer((who, 897), last, 1)?;
            }
        }
        let six = plan.roll == AGAIN_ROLL;
        if six {
            for w in self.on(119) {
                if w.0 == who.0 && w != who {
                    self.offer((w, 119), w, 2)?;
                }
            }
            if self.has(who, 115) {
                self.set(who, 115, 1);
            }
            if self.has(who, 121) && !self.has_key(who) {
                self.fire(who, 121);
                self.shield(who, 121);
            }
            if self.has(who, 124) {
                self.fire(who, 124);
                self.gain((who, 124), who, 6)?;
                self.encore = false;
            } else if self.encore
                && self.has(who, 111)
                && self.may(who, 111, "skip the extra roll?")?
            {
                self.fire(who, 111);
                self.encore = false;
            }
            if self.has(who, 94) && plan.by != 94 {
                self.set(who, 94, 1);
            }
            if plan.by == 88 {
                self.encore = false;
            }
        }
        if six && plan.by == 94 && !self.at_home(who) && !self.at_goal(who) {
            self.news
                .push("rolled another 6 on it, which sends it home".into());
            self.send_home(who);
        }
        if plan.roll == 5 && self.has(who, 120) && self.homebodies(who.0).is_empty() {
            self.fire(who, 120);
            self.extra.push(false);
        }
        if plan.roll == 1 && self.has(who, 338) {
            self.fire(who, 338);
            self.send_home(who);
        }
        if plan.bonus && self.has(who, 229) {
            self.fire(who, 229);
            self.extra.push(false);
        }
        if plan.bonus {
            for w in self.any(223) {
                if w.0 == who.0 && !self.has_key(who) {
                    self.fire(w, 223);
                    self.shield(who, 223);
                }
            }
        }
        if plan.by == 321 {
            let ahead = self.cell(who).map(|c| self.shift(c, 1));
            if let Some(foe) = ahead.and_then(|c| self.barrier_on(c)).map(|b| b[0]) {
                self.hop((who, 321), foe, 1, false)?;
            }
        }
        // The steps it could not use.
        if plan.rest > 0 && (plan.by == 138 || self.own(who, 685)) {
            let id = if plan.by == 138 { 138 } else { 685 };
            let mut others: Vec<Who> = self.of(who.0).filter(|&p| p != who).collect();
            others.retain(|&p| self.can_hop(p, plan.rest as i64));
            let text = format!("who moves the other {}?", plan.rest);
            if let Some(ally) = self.pick(who, id, &text, &others, true)? {
                self.fire(who, id);
                self.hop((who, id), ally, plan.rest as i64, id == 138)?;
            }
        }
        // It can risk more steps.
        while plan.roll > 0 && self.has(who, 76) && self.can_hop(who, 2) {
            if !self.may(who, 76, "roll for 2 more squares? A 1 sends it back")? {
                break;
            }
            self.fire(who, 76);
            if self.die()? == 1 {
                let back = self.memory.start[who.1].and_then(|p| self.board.track_index(who.0, p));
                match back.or(start) {
                    Some(cell) if self.has_room(who, cell) => {
                        self.jump(who, cell, false)?;
                    }
                    _ => {}
                }
                break;
            }
            self.hop((who, 76), who, 2, true)?;
        }
        Ok(())
    }

    // Moves that spend nothing.

    /// true if there is room for a pawn on a square of the track.
    pub(super) fn has_room(&self, who: Who, cell: usize) -> bool {
        let there = self.on_cell(cell);
        there.iter().filter(|&&p| p != who).count() < SQUARE_CAPACITY && self.can_stop(who, cell)
    }

    fn hop_plan(&self, who: Who, steps: i64, capture: bool) -> Option<Plan> {
        if self.at_goal(who) || steps == 0 {
            return None;
        }
        self.route(who, steps.abs(), Way::hop(steps < 0, capture))
            .filter(|p| self.can_end(p))
    }

    pub(super) fn can_hop(&self, who: Who, steps: i64) -> bool {
        !self.under(Kind::NoMove, who) && self.hop_plan(who, steps, false).is_some()
    }

    /// Moves a pawn some squares, back if they are negative. A foe that cannot
    /// go all the way goes as far as it can. true if it moved.
    pub(super) fn hop(&mut self, by: (Who, u16), who: Who, steps: i64, capture: bool) -> Res<bool> {
        let foe = by.0 .0 != who.0;
        let mut steps = self.amp(by.0, steps);
        if self.at_home(who) || self.at_goal(who) {
            return Ok(false);
        }
        let mut who = who;
        if foe {
            if self.is_held(who) {
                return Ok(false);
            }
            match self.aim(by.0, by.1, who)? {
                Some(target) => who = target,
                None => return Ok(false),
            }
        }
        let mut plan = self.hop_plan(who, steps, capture);
        while foe && plan.is_none() && steps != 0 {
            steps -= steps.signum();
            plan = self.hop_plan(who, steps, capture);
        }
        let Some(plan) = plan else { return Ok(false) };
        if foe && steps < 0 && self.own(who, 1009) {
            let due = self.var(who, 1009) - steps;
            self.set(who, 1009, due);
        }
        self.travel(plan)?;
        Ok(true)
    }

    /// true if foe abilities cannot push, pull or swap a pawn.
    pub(super) fn is_held(&self, who: Who) -> bool {
        self.has(who, 66)
            || (self.has(who, 749) && self.points(who) > 0)
            || self
                .on(1001)
                .iter()
                .any(|&w| w.0 == who.0 && self.with(w, who))
    }

    /// Offers a pawn some squares, if it can move them. They capture nothing.
    pub(super) fn offer(&mut self, by: (Who, u16), who: Who, steps: i64) -> Res<bool> {
        let steps_now = self.amp(by.0, steps);
        if !self.can_hop(who, steps_now) {
            return Ok(false);
        }
        let name = self.label(who, by.0 .0).to_lowercase();
        let way = if steps < 0 { "back " } else { "" };
        let text = format!("move {name} {way}{}?", steps_now.abs());
        if !self.may(by.0, by.1, &text)? {
            return Ok(false);
        }
        self.fire(by.0, by.1);
        self.hop(by, who, steps, false)
    }

    /// Offers some squares to any pawn of a team.
    pub(super) fn offer_any(&mut self, by: (Who, u16), steps: i64, capture: bool) -> Res {
        let player = by.0 .0;
        let mut pawns: Vec<Who> = self.of(player).collect();
        pawns.retain(|&p| self.can_hop(p, steps));
        let text = format!("who moves {steps}?");
        if let Some(who) = self.pick(by.0, by.1, &text, &pawns, true)? {
            self.hop(by, who, steps, capture)?;
        }
        Ok(())
    }

    /// Offers some squares to each ally of a pawn.
    pub(super) fn offer_all(&mut self, by: (Who, u16), steps: i64) -> Res {
        for ally in self.allies(by.0) {
            self.offer(by, ally, steps)?;
        }
        Ok(())
    }

    /// Moves a pawn of the track straight to a square of it. With `capture` it
    /// captures who is there. true if it did.
    pub(super) fn jump(&mut self, who: Who, cell: usize, capture: bool) -> Res<bool> {
        let to = self.progress_on(who, cell);
        self.jump_to(who, to, capture)
    }

    pub(super) fn jump_to(&mut self, who: Who, to: usize, capture: bool) -> Res<bool> {
        let Some(from) = self.pawn(who).progress else {
            return Ok(false);
        };
        let plan = Plan {
            who,
            from,
            to,
            path: vec![to],
            roll: 0,
            bonus: false,
            back: false,
            capture,
            main: false,
            by: 0,
            used: Vec::new(),
            over: None,
            rest: 0,
        };
        if from == to || !self.can_end(&plan) {
            return Ok(false);
        }
        self.travel(plan)?;
        Ok(true)
    }

    /// Swaps the places of two pawns of the track. Nothing is captured.
    pub(super) fn swap_places(&mut self, by: Who, id: u16, a: Who, b: Who) -> Res<bool> {
        let (Some(at_a), Some(at_b)) = (self.cell(a), self.cell(b)) else {
            return Ok(false);
        };
        for p in [a, b] {
            if p.0 != by.0 && (self.is_held(p) || !self.hit(by, id, p)?) {
                return Ok(false);
            }
        }
        let (to_a, to_b) = (self.progress_on(a, at_b), self.progress_on(b, at_a));
        self.put(a, Some(to_a), &[]);
        self.put(b, Some(to_b), &[]);
        Ok(true)
    }
}
