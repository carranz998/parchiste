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
        // On a safe square with somebody who holds it.
        let held = self.on_safe(who)
            && self
                .theirs_on(who.0, Rule::HoldOnSafe)
                .any(|s| i64::from(value) < s.n && self.with(s.who, who));
        let mut bans = self.theirs_on(who.0, Rule::BanBonus);
        !(bound
            || kept
            || held
            || self.under(Kind::NoMove, who)
            || (bonus && bans.any(|s| self.near(s.who, who, s.reach))))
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
        let Some(cell) = self.cell(who) else {
            // In the hallway.
            return (n, true, used);
        };
        if bonus {
            for s in self.all_own(who, Rule::BonusStride) {
                n += s.n;
                used.push(s.by());
            }
            return (n, true, used);
        }
        let team = who.0;
        let key = self.has_key(who);
        // What doubles it, and what halves it.
        if let Some(s) = self.own(who, Rule::DoubleStride) {
            n *= 2;
            capture = false;
            used.push(s.by());
        }
        if let Some(token) = self.team_marker(team, cell, Marker::Double) {
            n *= 2;
            capture = false;
            used.push((token.by, token.ability));
        }
        if let Some(s) = self.own(who, Rule::HalfFirstMove) {
            if self.var(who, s.id) == 1 {
                n = (n + 1) / 2;
                used.push(s.by());
            }
        }
        // What adds to it.
        for (rule, captures) in [(Rule::Stride, true), (Rule::QuietStride, false)] {
            for s in self.all_own(who, rule) {
                n += s.n;
                capture &= captures;
                used.push(s.by());
            }
        }
        for s in self.ours(team, Rule::StrideFromHere) {
            if self.with(s.who, who) {
                n += s.n;
                used.push(s.by());
            }
        }
        for s in self.ours(team, Rule::CarrierStride) {
            if key && s.who != who && self.near(s.who, who, s.reach) {
                n += s.n;
                capture = false;
                used.push(s.by());
            }
        }
        for s in self.ours(team, Rule::FormationStride) {
            if self.in_formation(s.who, s.reach)
                && self.near(s.who, who, s.reach)
                && self.in_formation(who, s.reach)
            {
                n += s.n;
                capture = false;
                used.push(s.by());
            }
        }
        for s in self.theirs_on(team, Rule::GateDrag) {
            if key && self.near_cell(s.who, self.gate(team), s.reach) {
                n -= s.n;
                used.push(s.by());
            }
        }
        if let Some(s) = self.own(who, Rule::StrideCap).filter(|s| n > s.n) {
            n = s.n;
            used.push(s.by());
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
        if real {
            let foes = pawns[0].0 != who.0;
            let opens = |s: Source| self.near_cell(s.who, cell, s.reach);
            let passes = way.through
                || self.has(who, Rule::PassBarriers).is_some()
                || (foes && self.ours(who.0, Rule::OpenBarriers).any(opens));
            return !passes;
        }
        if way.through {
            return false;
        }
        if self.is_marked(cell, Marker::Wall) {
            return true;
        }
        let line = |w: Who| {
            self.allies(w).iter().any(|&a| {
                self.next_to(a, w) && (self.cell(a) == Some(cell) || self.cell(w) == Some(cell))
            })
        };
        let short = |p: Who| {
            let block = self.has(p, Rule::BlockShortMoves);
            block.is_some_and(|s| steps <= s.n)
        };
        // Those that stop everyone, then those that only stop foes.
        pawns
            .iter()
            .any(|&p| self.under(Kind::Wall, p) || (p.0 != who.0 && short(p)))
            || self
                .on(Rule::LongBarrier)
                .iter()
                .any(|s| line(s.who) && self.near_cell(s.who, cell, 1))
            || self.theirs_on(who.0, Rule::LineBlocks).any(|s| {
                let w = s.who;
                self.in_line(w)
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
                let mut pioneers = self.goal(Rule::OvershootGoal);
                pioneers.retain(|s| s.who.0 == who.0);
                if let Some(s) = pioneers.first() {
                    plan.used.push(s.by());
                } else if let Some(s) = self.own(who, Rule::BounceAtGoal) {
                    plan.used.push(s.by());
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
            if let (Some(cell), true) = (cell, way.main) {
                if left > 1 {
                    let turn = i64::from(self.turns.iter().sum::<u32>());
                    let snag = self
                        .theirs_on(who.0, Rule::StopFirstPast)
                        .find(|s| self.cell(s.who) == Some(cell));
                    if let Some(s) = snag.filter(|s| self.var(s.who, s.id) != turn) {
                        plan.used.push(s.by());
                        left = 2;
                    }
                    let stop = self
                        .theirs_on(who.0, Rule::StopBeside)
                        .find(|s| self.near_cell(s.who, cell, 1));
                    if let Some(s) = stop.filter(|s| self.cell(s.who) != Some(cell)) {
                        plan.used.push(s.by());
                        left = 1;
                    }
                }
                if left > 1 && self.is_safe(cell) {
                    let more = self.has(who, Rule::StrideOverSafe);
                    // Once.
                    if let Some(s) = more.filter(|s| !plan.used.contains(&s.by())) {
                        plan.used.push(s.by());
                        left += s.n;
                    }
                }
            }
            plan.path.push(next);
            at = next;
            // Squares that do not count.
            let ally = pawns.iter().any(|p| p.0 == who.0);
            if let (true, Some(s)) = (ally, self.has(who, Rule::SkipAllies)) {
                if !plan.used.contains(&s.by()) {
                    plan.used.push(s.by());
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
        if self.is_marked(cell, Marker::Wall) {
            return false;
        }
        let foe = |rule: Rule, test: &dyn Fn(Who, usize) -> bool| {
            self.theirs_on(who.0, rule).any(|s| test(s.who, s.reach))
        };
        let on = |w: Who| self.cell(w) == Some(cell);
        !(foe(Rule::BanStopOnSafe, &|w, _| {
            on(w) && self.is_safe(cell) && !self.is_start(cell)
        }) || foe(Rule::BanStopAtGate, &|w, _| self.gate(w.0) == cell)
            || foe(Rule::BanLoadedStop, &|w, reach| {
                self.is_loaded(who) && self.near_cell(w, cell, reach) && !on(w)
            })
            || foe(Rule::BanStopBeside, &|w, _| {
                self.near_cell(w, cell, 1) && !on(w)
            }))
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
        let mut add = |plan: Option<Plan>, (holder, by): (Who, u16)| {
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
        add(plain.clone(), (who, 0));
        let (entry, trip) = (self.board.entry_steps(), self.board.trip_length());
        let has = |rule| self.has(who, rule);
        // Barriers it can only pass once, or for a price.
        if blocked {
            let through = Way {
                through: true,
                ..way.clone()
            };
            let past = self.route(who, steps, through);
            if let Some(s) = has(Rule::PassBarrierOnce) {
                add(past.clone(), s.by());
            }
            for s in self.theirs_on(who.0, Rule::BarrierToll) {
                if self.points(who) >= s.count() && self.in_barrier(s.who) {
                    add(past.clone(), s.by());
                }
            }
            let short = Way {
                short: true,
                ..way.clone()
            };
            let stop = self.route(who, steps, short);
            if let Some(s) = has(Rule::RamBarrier) {
                add(stop.filter(|p| p.to <= entry), s.by());
            }
        }
        if bonus {
            for s in self.ours(who.0, Rule::TuneBonus) {
                for n in [steps - s.n, steps + s.n] {
                    add(self.route(who, n, quiet.clone()), s.by());
                }
            }
            return plans;
        }
        let Some(cell) = self.cell(who) else {
            return plans;
        };
        if let Some(s) = has(Rule::TuneRoll) {
            for n in [steps - s.n, steps + s.n] {
                add(self.route(who, n, quiet.clone()), s.by());
            }
        }
        if let Some(s) = has(Rule::TuneCapture) {
            for n in [steps - s.n, steps + s.n] {
                let plan = self.route(who, n, way.clone());
                add(plan.filter(|p| !self.victims(p).is_empty()), s.by());
            }
        }
        if let Some(s) = has(Rule::MoveBack) {
            add(self.route(who, steps, quiet_back), s.by());
        }
        if let Some(s) = has(Rule::CaptureBack) {
            let plan = self.route(who, steps, backward);
            add(plan.filter(|p| !self.victims(p).is_empty()), s.by());
        }
        // To a square, whatever the steps.
        if let Some(s) = has(Rule::HopToSafe).filter(|s| value == s.count()) {
            if let Some(safe) = self.next_safe(cell, 1) {
                let steps = self.dist(cell, safe) as i64;
                add(self.route(who, steps, way.clone()), s.by());
            }
        }
        // Stopping early.
        if let Some(plain) = &plain {
            let (anywhere, at_gate) = (has(Rule::StopEarly), has(Rule::StopAtGate));
            for (i, &at) in plain.path.iter().enumerate() {
                let n = i as i64 + 1;
                if n >= steps {
                    break;
                }
                let Some(c) = self.board.track_index(who.0, at) else {
                    continue;
                };
                let there = self.on_cell(c);
                let stop = || {
                    let way = Way {
                        capture: true,
                        ..way.clone()
                    };
                    self.route(who, n, way)
                };
                if let Some(s) = anywhere {
                    add(stop(), s.by());
                }
                if let Some(s) = at_gate.filter(|_| at == entry) {
                    add(stop(), s.by());
                }
                for &p in &there {
                    if p.0 == who.0 && p != who {
                        let loaded = self.has(p, Rule::StopLoadedHere);
                        if let Some(s) = loaded.filter(|_| self.is_loaded(who)) {
                            add(stop(), s.by());
                        }
                        if let Some(s) = self.has(p, Rule::StopHere) {
                            add(stop(), s.by());
                        }
                    }
                }
            }
        }
        if value == AGAIN_ROLL {
            for s in self.all_own(who, Rule::SixAs) {
                add(self.route(who, s.n, way.clone()), s.by());
            }
        }
        if let Some(s) = has(Rule::RollAs).filter(|s| value != s.count()) {
            add(self.route(who, s.n, way.clone()), s.by());
        }
        // Capturing foes it goes past.
        let mut past = Vec::new();
        if let (Some(plain), Some(s)) = (&plain, has(Rule::CapturePast)) {
            for &at in &plain.path[..plain.path.len() - 1] {
                let Some(c) = self.board.track_index(who.0, at) else {
                    break;
                };
                let there = self.on_cell(c);
                if let ([foe], true) = (&there[..], capture) {
                    let open = foe.0 != who.0 && (!self.is_safe(c) || self.has_key(*foe));
                    let mut plan = plain.clone();
                    plan.over = Some(*foe);
                    if open && !self.is_shielded(*foe, &plan) {
                        // A plan of its own, though it ends the same.
                        plan.by = s.id;
                        plan.used.push(s.by());
                        if self.can_end(&plan) {
                            past.push(plan.clone());
                        }
                    }
                }
            }
        }
        plans.extend(past);
        let mut add = |plan: Option<Plan>, (holder, by): (Who, u16)| {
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
        if self.gate_open(who) {
            let beside = self.gap(cell, gate) == 1 && self.has_lapped(who);
            if let Some(s) = has(Rule::SideGate).filter(|_| beside) {
                add(inside(steps as usize), s.by());
            }
        } else if let Some(s) = has(Rule::TurnAtGate) {
            // It turns round at the gate.
            let to_gate = entry.saturating_sub(from);
            if to_gate > 0 && (to_gate as i64) < steps {
                let rest = steps as usize - to_gate;
                let mut plan = self.route(who, to_gate as i64, quiet.clone());
                if let Some(p) = &mut plan {
                    for i in 1..=rest.min(entry) {
                        p.path.push(entry - i);
                        p.to = entry - i;
                    }
                }
                add(plan, s.by());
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
        if let Some(toll) = catalog::change(plan.by, Rule::BarrierToll) {
            self.pay(who, toll.n as u32);
            let holder = plan.used.last().map_or(who, |u| u.0);
            self.gain(holder, toll.n as u32)?;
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
            if catalog::change(id, Rule::StopFirstPast).is_some() {
                let turn = i64::from(self.turns.iter().sum::<u32>());
                self.set(w, id, turn);
            }
            if catalog::change(id, Rule::HalfFirstMove).is_some() {
                self.set(w, id, 0);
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
                if let (Some(Marker::Mile(n)), true) = (t.marker(), t.cell == c && t.by.0 == who.0)
                {
                    self.fire(t.by, t.ability);
                    self.gain(who, n)?;
                }
            }
        }
        for p in pawns {
            if self.cell(p).is_none() {
                continue;
            }
            if p.0 == who.0 {
                for w in [p, who] {
                    if let Some(s) = self.has(w, Rule::MovePassedAlly) {
                        self.offer(s.by(), p, s.n)?;
                    }
                }
                let shield = self.has(p, Rule::ShieldPassing);
                if let Some(s) = shield.filter(|_| !self.has_key(who)) {
                    self.fire(p, s.id);
                    self.shield(who, s.id);
                }
                for w in [who, p] {
                    if let Some(s) = self.has(w, Rule::DonatePassing) {
                        self.swap_points(w, s.id, who, p)?;
                    }
                }
                if let Some(s) = self.has(who, Rule::HandKeyPassing) {
                    if self.may(who, s.id, "hand over the key?")? {
                        self.fire(who, s.id);
                        self.hand_over(who, p)?;
                    }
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
            if let Some(s) = self.has(who, Rule::Ferry).filter(|_| start != to) {
                let mates: Vec<Who> = mates
                    .iter()
                    .copied()
                    .filter(|&m| self.cell(m) == Some(start))
                    .collect();
                if self.has_room(who, to) && self.on_cell(to).len() < SQUARE_CAPACITY {
                    if let Some(m) = self.pick(who, s.id, "who rides along?", &mates, true)? {
                        self.fire(who, s.id);
                        self.jump(m, to, false)?;
                    }
                }
            }
        }
        for &n in neighbours {
            if self.cell(n).is_none() || self.next_to(n, who) {
                continue;
            }
            if let Some(s) = self.has(who, Rule::MoveLeftAlly) {
                self.offer(s.by(), n, s.n)?;
            }
            if let (Some(s), Some(start)) = (self.has(n, Rule::FillGap), start) {
                if self.has_room(n, start) && self.may(n, s.id, "move onto the square it left?")? {
                    self.fire(n, s.id);
                    self.jump(n, start, false)?;
                }
            }
        }
        if let Some(left) = barrier {
            let alone = self.cell(left).is_some() && !self.with(left, who);
            if let Some(s) = self.has(who, Rule::LeaveWall).filter(|_| alone) {
                self.fire(who, s.id);
                self.affect(Kind::Wall, left, who, s.id, End::Start(who.0));
            }
        }
        if self.has_key(who) {
            for s in self.ours_on(who.0, Rule::FollowCarrier) {
                if s.who != who {
                    self.offer(s.by(), s.who, steps)?;
                }
            }
        }
        for s in self.on(Rule::Partner) {
            let friend = self.decode(self.var(s.who, s.id));
            if s.who == who {
                if let Some(f) = friend.filter(|&f| self.cell(f).is_some()) {
                    self.offer(s.by(), f, s.n)?;
                }
            } else if friend == Some(who) {
                self.offer(s.by(), s.who, s.n)?;
            }
        }
        if let Some(s) = self.has(who, Rule::MoveLast).filter(|_| was_first) {
            let last = self
                .allies(who)
                .into_iter()
                .min_by_key(|&a| self.pawn(a).progress);
            if let Some(last) = last {
                self.offer(s.by(), last, s.n)?;
            }
        }
        let six = plan.roll == AGAIN_ROLL;
        if six && catalog::change(plan.by, Rule::SixAsEndsRolls).is_some() {
            self.encore = false;
        }
        if plan.bonus {
            for s in self.ours(who.0, Rule::ShieldBonusMover) {
                if !self.has_key(who) {
                    self.fire(s.who, s.id);
                    self.shield(who, s.id);
                }
            }
        }
        if let Some(ram) = catalog::change(plan.by, Rule::RamBarrier) {
            let ahead = self.cell(who).map(|c| self.shift(c, 1));
            if let Some(foe) = ahead.and_then(|c| self.barrier_on(c)).map(|b| b[0]) {
                self.hop((who, plan.by), foe, ram.n, false)?;
            }
        }
        // It can risk more steps.
        while let Some(s) = self.has(who, Rule::PushLuck).filter(|_| plan.roll > 0) {
            let text = format!("roll for {} more squares? A 1 sends it back", s.n);
            if !self.can_hop(who, s.n) || !self.may(who, s.id, &text)? {
                break;
            }
            self.fire(who, s.id);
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
            self.hop(s.by(), who, s.n, true)?;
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
