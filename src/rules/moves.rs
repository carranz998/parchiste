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
            short: false,
            used: Vec::new(),
        }
    }
}

impl Match {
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
        !(bound
            || kept
            || self.under(Kind::NoMove, who)
            || (held)
            || (bonus && self.on(226).iter().any(ban)))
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
            return (n, true, used);
        };
        if bonus {
            let mut add = |w: Who, id: u16, k: i64| {
                n += k;
                used.push((w, id));
            };
            if has(228) {
                add(who, 228, 2);
            }
            return (n, true, used);
        }
        let key = self.has_key(who);
        // What doubles it, and what halves it.
        let on_catapult = self
            .tokens
            .iter()
            .find(|t| t.ability == 952 && t.cell == cell && t.by.0 == who.0);
        if self.homes(who.0) >= 2 && has(926) {
            n *= 2;
            capture = false;
            used.push((who, 926));
        }
        if let Some(token) = on_catapult {
            n *= 2;
            capture = false;
            used.push((token.by, 952));
        }
        if self.var(who, 31) == 1 && has(31) {
            n = (n + 1) / 2;
            used.push((who, 31));
        }
        // What adds to it.
        let team_key = self.team_key(who.0);
        let segment = self.dist(self.start(who.0), cell) < self.ring() / self.pawns.len();
        let foe_behind = self
            .foes(who.0)
            .iter()
            .any(|&f| self.ahead(f, who).is_some_and(|d| d > 0 && d <= 6));
        let own: [(u16, bool, i64, bool); 12] = [
            (74, self.dist(cell, self.gate(who.0)) <= 10, 1, false),
            (416, !team_key, 1, false),
            (482, key && !foe_behind, 2, true),
            (829, self.is_alone(who, 3), 1, true),
            (857, cell == self.start(who.0), 2, true),
            (911, segment, 2, false),
            (912, self.is_rear(who), 2, false),
            (920, self.homebodies(who.0).is_empty(), 1, false),
            (
                929,
                !self.homebodies(who.0).is_empty(),
                (self.homebodies(who.0).len() as i64).min(2),
                false,
            ),
            (467, key, -1, false),
            (478, key, -1, false),
            (742, self.points(who) > 0, -1, false),
        ];
        for (id, when, k, quiet) in own {
            if when && has(id) {
                n += k;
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
                n += 1;
                used.push((w, 56));
            }
        }
        for w in friends(875) {
            if key && w != who && self.near(w, who, 6) {
                n += 1;
                capture = false;
                used.push((w, 875));
            }
        }
        for w in friends(916) {
            if self.in_formation(w) && self.near(w, who, 6) && self.in_formation(who) {
                n += 1;
                capture = false;
                used.push((w, 916));
            }
        }
        if key {
            for w in self.on(862) {
                if w.0 != who.0 && self.near_cell(w, self.gate(who.0), 6) {
                    n -= 1;
                    used.push((w, 862));
                }
            }
        }
        if key && has(454) && n > 4 {
            n = 4;
            used.push((who, 454));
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
            let passes = way.through
                || has(329)
                || (foes && ally_with(326, &|w| self.near_cell(w, cell, 1)));
            return !passes;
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
        let line = |w: Who| {
            self.allies(w).iter().any(|&a| {
                self.next_to(a, w) && (self.cell(a) == Some(cell) || self.cell(w) == Some(cell))
            })
        };
        // Those that stop everyone, then those that only stop foes.
        pawns.iter().any(|&p| {
            self.under(Kind::Wall, p) || (p.0 != who.0 && (self.has(p, 325) && steps <= 2))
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
        let shut = self.under(Kind::Shut, who);
        self.has_key(who) && (!shut)
    }

    fn step_back(&self, progress: usize) -> usize {
        progress.checked_sub(1).unwrap_or(self.ring() - 1)
    }

    /// The way of a pawn over some steps, or `None` if it is blocked or past the
    /// goal. It does not look at who is on the last square.
    pub(super) fn route(&self, who: Who, steps: i64, way: Way) -> Option<Plan> {
        let from = self.pawn(who).progress?;
        let entry = self.board.entry_steps();
        let open = self.gate_open(who);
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
            k
        };
        while left > 0 {
            let next = if way.back || turned {
                Some(self.step_back(at))
            } else {
                // Nor does it go in before a full lap.
                let open = open && (at != entry || self.laps_after(who, None, &plan.path).0);
                self.board.advance(at, 1, open)
            };
            let Some(next) = next else {
                // Past the goal.
                let mut pioneers = self.goal(736);
                pioneers.retain(|w| w.0 == who.0);
                if let Some(&w) = pioneers.first() {
                    plan.used.push((w, 736));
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
            if left > 1 && self.is_wall(who, next, &way, steps) {
                if way.short && !plan.path.is_empty() {
                    plan.rest = left as usize;
                    break;
                } else {
                    return None;
                }
            }
            if let (Some(cell), true, false) = (cell, way.main, false) {
                let stops = |w: &&Who| w.0 != who.0 && self.cell(**w) == Some(cell);
                if left > 1 {
                    let turn = i64::from(self.turns.iter().sum::<u32>());
                    if let Some(&w) = self.on(80).iter().find(stops) {
                        if self.var(w, 80) != turn {
                            plan.used.push((w, 80));
                            left = 2;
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
                if let (Some(cell), true) = (cell, left > 1) {
                    if self.is_safe(cell) && self.has(who, 67) {
                        left += extra(&mut plan, who, 67, 1);
                    }
                }
            }
            plan.path.push(next);
            at = next;
            // Squares that do not count.
            let ally = pawns.iter().any(|p| p.0 == who.0);
            if ally && self.has(who, 57) {
                if !plan.used.contains(&(who, 57)) {
                    plan.used.push((who, 57));
                }
                if plan.path.len() < 3 * self.ring() {
                    continue;
                }
            }
            left -= 1;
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
        if there.len() - taken >= SQUARE_CAPACITY {
            return false;
        }
        cell.is_none_or(|cell| self.can_stop(who, cell))
    }

    /// true unless an ability keeps a pawn from ending a move on a square.
    pub(super) fn can_stop(&self, who: Who, cell: usize) -> bool {
        if self
            .tokens
            .iter()
            .any(|t| t.ability == 334 && t.cell == cell)
        {
            return false;
        }
        let foe = |id: u16, test: &dyn Fn(Who) -> bool| {
            self.any(id).iter().any(|&w| w.0 != who.0 && test(w))
        };
        let on = |w: Who| self.cell(w) == Some(cell);
        let next = |w: Who| self.near_cell(w, cell, 1) && !on(w);
        !(foe(283, &|w| {
            on(w) && self.is_safe(cell) && !self.is_start(cell)
        }) || foe(664, &|w| self.cell(w).is_some() && self.gate(w.0) == cell)
            || foe(808, &|w| {
                self.is_loaded(who) && self.near_cell(w, cell, 2) && !on(w)
            })
            || foe(924, &next))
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
            if own(321) && on {
                add(stop.clone().filter(|p| p.to <= entry), 321, who);
            }
        }
        if bonus {
            for w in team(231) {
                for n in [steps - 1, steps + 1] {
                    add(self.route(who, n, quiet.clone()), 231, w);
                }
            }
            return plans;
        }
        let Some(cell) = self.cell(who) else {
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
        for (id, when) in [(41, true), (471, key)] {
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
            if let (true, Some(safe)) = (has(46), self.next_safe(cell, 1)) {
                let steps = self.dist(cell, safe) as i64;
                add(self.route(who, steps, way.clone()), 46, who);
            }
        }
        // Stopping early.
        if let Some(plain) = &plain {
            for (i, &at) in plain.path.iter().enumerate() {
                let n = i as i64 + 1;
                if n >= steps {
                    break;
                }
                let Some(c) = self.board.track_index(who.0, at) else {
                    continue;
                };
                let there = self.on_cell(c);
                let stop = |capture| {
                    let way = Way {
                        capture,
                        ..way.clone()
                    };
                    self.route(who, n, way)
                };
                if has(71) {
                    add(stop(true), 71, who);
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
        if value == AGAIN_ROLL && has(88) {
            add(self.route(who, 12, way.clone()), 88, who);
        }
        if value == AGAIN_ROLL && has(126) {
            add(self.route(who, 1, way.clone()), 126, who);
        }
        if has(130) && value != 3 {
            add(self.route(who, 3, way.clone()), 130, who);
        }
        // Capturing foes it goes past.
        let mut past = Vec::new();
        if let Some(plain) = &plain {
            for &at in &plain.path[..plain.path.len() - 1] {
                let Some(c) = self.board.track_index(who.0, at) else {
                    break;
                };
                let there = self.on_cell(c);
                if let ([foe], true) = (&there[..], capture) {
                    let open = foe.0 != who.0 && (!self.is_safe(c) || self.has_key(*foe));
                    let mut plan = plain.clone();
                    plan.over = Some(*foe);
                    if open && !self.is_shielded(*foe, &plan) && has(183) {
                        // A plan of its own, though it ends the same.
                        plan.by = 183;
                        plan.used.push((who, 183));
                        if self.can_end(&plan) {
                            past.push(plan.clone());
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
        // Entering the hallway in other ways.
        let gate = self.gate(who.0);
        let inside = |n: usize| {
            let mut plan = self.route(who, 1, quiet.clone())?;
            let path: Vec<usize> = (1..=n).map(|i| entry + i).collect();
            plan.to = *path.last()?;
            plan.path = path;
            (plan.to <= trip).then_some(plan)
        };
        if key
            && self.gate_open(who)
            && has(656)
            && self.gap(cell, gate) == 1
            && self.has_lapped(who)
        {
            add(inside(steps as usize), 656, who);
        }
        if !self.gate_open(who) {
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
        plans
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
        if plan.by == 320 {
            self.pay(who, 2);
            let holder = plan.used.last().map_or(who, |u| u.0);
            self.gain(holder, 2)?;
        }
        if plan.from <= entry
            && plan.to > entry
            && self.has_key(who)
            && self.warden(who, &mut plan)?
        {
            return Ok(true);
        }
        if plan.capture {
            for victim in self.victims(&plan) {
                match self.reply(&mut plan, victim)? {
                    Reply::None => {}
                    Reply::Again => return Ok(false),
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
                31 => self.set(w, id, 0),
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
            self.entered(who)?;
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
                    self.gain(who, 1)?;
                }
            }
        }
        for p in pawns {
            if self.cell(p).is_none() {
                continue;
            }
            if p.0 == who.0 {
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
        if six && plan.by == 88 {
            self.encore = false;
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
        let mut steps = steps;
        if self.at_home(who) || self.at_goal(who) {
            return Ok(false);
        }
        let mut plan = self.hop_plan(who, steps, capture);
        while foe && plan.is_none() && steps != 0 {
            steps -= steps.signum();
            plan = self.hop_plan(who, steps, capture);
        }
        let Some(plan) = plan else { return Ok(false) };
        self.travel(plan)?;
        Ok(true)
    }

    /// Offers a pawn some squares, if it can move them. They capture nothing.
    pub(super) fn offer(&mut self, by: (Who, u16), who: Who, steps: i64) -> Res<bool> {
        if !self.can_hop(who, steps) {
            return Ok(false);
        }
        let name = self.label(who, by.0 .0).to_lowercase();
        let way = if steps < 0 { "back " } else { "" };
        let text = format!("move {name} {way}{}?", steps.abs());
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
    pub(super) fn swap_places(&mut self, a: Who, b: Who) {
        let (Some(at_a), Some(at_b)) = (self.cell(a), self.cell(b)) else {
            return;
        };
        let (to_a, to_b) = (self.progress_on(a, at_b), self.progress_on(b, at_a));
        self.put(a, Some(to_a), &[]);
        self.put(b, Some(to_b), &[]);
    }
}
