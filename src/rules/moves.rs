//! Moving pawns: how far, along which squares, and what happens on the way.

use super::ask::Res;
use super::capture::Reply;
use super::catalog::AbilityRef;
use super::changes::{Marker, Rule};
use super::effects::Kind;
use super::model::{Who, AGAIN_ROLL, SQUARE_CAPACITY};
use super::query::Source;
use super::turn_state::Only;
use super::Match;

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
    /// The ability that makes it possible, if one does.
    pub by: Option<AbilityRef>,
    /// Every ability that changes it.
    pub used: Vec<(Who, AbilityRef)>,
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
    pub used: Vec<(Who, AbilityRef)>,
}

impl Way {
    /// For a move that is the effect of an ability.
    pub fn hop(back: bool, capture: bool, bonus: bool) -> Self {
        Self {
            roll: 0,
            bonus,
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
        let six = value == AGAIN_ROLL && !bonus && self.own(who, Rule::NoSixMoves).is_some();
        let kept = self
            .now
            .bonus
            .is_some_and(|b| bonus && b.own && b.earner != who.1);
        // On a safe square with somebody who holds it.
        let held = self.on_safe(who)
            && self
                .theirs_on(who.0, Rule::HoldOnSafe)
                .any(|s| i64::from(value) < s.n && self.with(s.who, who));
        let mut bans = self.theirs_on(who.0, Rule::BanBonus);
        !(bound
            || six
            || kept
            || held
            || self.under(Kind::NoMove, who)
            || (bonus && bans.any(|s| self.near(s.who, who, s.reach))))
    }

    /// The steps a roll or a bonus is worth to a pawn, whether it can capture
    /// with them, and why.
    fn stride(&self, who: Who, value: u32, bonus: bool) -> (i64, bool, Vec<(Who, AbilityRef)>) {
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
            return (n, true, used);
        }
        let team = who.0;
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
        if let Some(s) = self.own(who, Rule::HalfStride) {
            n = (n + 1) / 2;
            used.push(s.by());
        }
        // What adds to it.
        for s in self.all_own(who, Rule::Stride) {
            n += s.n;
            used.push(s.by());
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
    fn is_wall(&self, who: Who, progress: usize, way: &Way) -> bool {
        let pawns = self.pawns_at(who.0, progress, Some(who));
        let real = self.is_barrier(&pawns);
        let Some(cell) = self.board.track_index(who.0, progress) else {
            return real && !way.through;
        };
        if real {
            return !(way.through || self.has(who, Rule::PassBarriers).is_some());
        }
        if way.through {
            return false;
        }
        let line = |w: Who| {
            self.allies(w).iter().any(|&a| {
                self.next_to(a, w) && (self.cell(a) == Some(cell) || self.cell(w) == Some(cell))
            })
        };
        let heavy = |p: Who| self.has(p, Rule::WallAlone).is_some() && !self.is_safe(cell);
        pawns.iter().any(|&p| self.under(Kind::Wall, p) || heavy(p))
            || self
                .on(Rule::LongBarrier)
                .iter()
                .any(|s| line(s.who) && self.near_cell(s.who, cell, 1))
    }

    /// true if a pawn can go on into its hallway.
    pub(super) fn gate_open(&self, who: Who) -> bool {
        let gate = self.gate(who.0);
        let blocked = |s: Source| self.cell(s.who) == Some(gate);
        self.has_key(who)
            && !self.under(Kind::Shut, who)
            && !self.theirs_on(who.0, Rule::BlockGate).any(blocked)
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
            by: None,
            used: way.used.clone(),
            over: None,
            rest: 0,
        };
        let mut at = from;
        while left > 0 {
            let next = if way.back {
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
                } else if !way.short {
                    return None;
                }
                plan.rest = left as usize;
                break;
            };
            let cell = self.board.track_index(who.0, next);
            let pawns = self.pawns_at(who.0, next, Some(who));
            if left > 1 && self.is_wall(who, next, &way) {
                if way.short && !plan.path.is_empty() {
                    plan.rest = left as usize;
                    break;
                } else {
                    return None;
                }
            }
            if way.bonus && left > 1 {
                let stop = self
                    .theirs_on(who.0, Rule::StopBonus)
                    .find(|s| pawns.contains(&s.who));
                if let Some(s) = stop {
                    plan.used.push(s.by());
                    plan.rest = left as usize;
                    break;
                }
            }
            if let (Some(cell), true) = (cell, way.main) {
                if left > 1 {
                    let turn = i64::from(self.turns.iter().sum::<u32>());
                    let snag = self
                        .theirs_on(who.0, Rule::StopFirstPast)
                        .find(|s| self.cell(s.who) == Some(cell));
                    if let Some(s) = snag.filter(|s| self.var(s.who, s.ability) != turn) {
                        plan.used.push(s.by());
                        left = 2;
                    }
                }
                for &p in pawns.iter().filter(|p| p.0 == who.0) {
                    if way.bonus || left <= 1 {
                        break;
                    }
                    let more = self.has(p, Rule::StridePast);
                    // Once.
                    if let Some(s) = more.filter(|s| !plan.used.contains(&s.by())) {
                        plan.used.push(s.by());
                        plan.capture = false;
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
        let on = |w: Who| self.cell(w) == Some(cell);
        let holds = self.is_safe(cell) && !self.is_start(cell);
        !(self
            .theirs_on(who.0, Rule::BanStopOnSafe)
            .any(|s| holds && on(s.who))
            || self
                .theirs_on(who.0, Rule::BanStopBeside)
                .any(|s| self.near_cell(s.who, cell, 1) && !on(s.who)))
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
        // A confused pawn can only go back.
        let confused = !bonus && self.under(Kind::Confused, who) && self.cell(who).is_some();
        let way = Way {
            roll: if bonus { 0 } else { value },
            bonus,
            back: confused,
            capture,
            main: true,
            through: false,
            short: false,
            used,
        };
        let mut add = |plan: Option<Plan>, by: Option<(Who, AbilityRef)>| {
            let Some(mut plan) = plan else { return };
            if let Some((holder, ability)) = by {
                plan.by = Some(ability);
                plan.used.push((holder, ability));
            }
            let seen = |p: &Plan| p.to == plan.to && (p.by == plan.by || p.by.is_none());
            let barred = self.now.barred.contains(&(who.1, plan.to));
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
        add(plain.clone(), None);
        if confused {
            return plans;
        }
        let has = |rule| self.has(who, rule);
        // Barriers it can only pass once, or for a price.
        if blocked {
            let through = Way {
                through: true,
                ..way.clone()
            };
            let past = self.route(who, steps, through);
            let bonuses = self.ours(who.0, Rule::BonusPassBarriers).next();
            if let Some(s) = bonuses.filter(|_| bonus) {
                add(past.clone(), Some(s.by()));
            }
            for s in self.theirs_on(who.0, Rule::BarrierToll) {
                if self.points(who) >= s.count() && self.in_barrier(s.who) {
                    add(past.clone(), Some(s.by()));
                }
            }
        }
        if bonus {
            return plans;
        }
        let Some(cell) = self.cell(who) else {
            // In the hallway.
            let home = self.own(who, Rule::GoalOnSix);
            if let Some(s) = home.filter(|_| value == AGAIN_ROLL) {
                let steps = self.board.trip_length() - from;
                add(self.route(who, steps as i64, way), Some(s.by()));
            }
            return plans;
        };
        if let Some(s) = has(Rule::MoveBack) {
            add(self.route(who, steps, quiet_back), Some(s.by()));
        }
        if let Some(s) = has(Rule::CaptureBack) {
            let plan = self.route(who, steps, backward);
            add(plan.filter(|p| !self.victims(p).is_empty()), Some(s.by()));
        }
        // To a square, whatever the steps.
        if let Some(s) = has(Rule::HopToSafe).filter(|s| value == s.count()) {
            if let Some(safe) = self.next_safe(cell, 1) {
                let steps = self.dist(cell, safe) as i64;
                add(self.route(who, steps, way.clone()), Some(s.by()));
            }
        }
        // Stopping early.
        if let Some(plain) = &plain {
            let meets = has(Rule::StopOnMeeting);
            let hunts = has(Rule::CaptureCarrierPast);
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
                let met = there.iter().any(|&p| p.0 == who.0 && p != who) || self.is_safe(c);
                if let Some(s) = meets.filter(|_| met) {
                    add(stop(), Some(s.by()));
                }
                let prey = there.iter().any(|&p| p.0 != who.0 && self.has_key(p));
                if let Some(s) = hunts.filter(|s| prey && n <= s.reach as i64) {
                    add(stop().filter(|p| !self.victims(p).is_empty()), Some(s.by()));
                }
            }
        }
        if value == AGAIN_ROLL {
            for s in self.all_own(who, Rule::SixAs) {
                add(self.route(who, s.n, way.clone()), Some(s.by()));
            }
        }
        if let Some(s) = has(Rule::RollAs) {
            let far = self.long(s.n);
            if i64::from(value) != far {
                add(self.route(who, far, quiet), Some(s.by()));
            }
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
                        plan.by = Some(s.ability);
                        plan.used.push(s.by());
                        if self.can_end(&plan) {
                            past.push(plan.clone());
                        }
                    }
                }
            }
        }
        plans.extend(past);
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
        let start = self.cell(who);
        // What it costs.
        if let Some(toll) = plan
            .by
            .and_then(|ability| ability.change(Rule::BarrierToll))
        {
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
                if plan.path.is_empty() {
                    break;
                }
            }
        }
        // The replies can have changed who is there.
        while !plan.path.is_empty() && !self.can_end(&plan) {
            self.shorten(&mut plan);
        }
        for (w, ability) in std::mem::take(&mut plan.used) {
            self.fire(w, ability);
            if ability.change(Rule::StopFirstPast).is_some() {
                let turn = i64::from(self.turns.iter().sum::<u32>());
                self.set(w, ability, turn);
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
        self.now.memory.moved.insert(who.1);
        if plan.main && !plan.bonus {
            self.effects
                .retain(|e| e.who != who || e.kind != Kind::Confused);
        }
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
            self.followed(&plan, start, &mates)?;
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
                    self.tell(t.by, t.ability);
                    self.gain(who, n)?;
                }
            }
        }
        for p in pawns {
            if self.cell(p).is_none() {
                continue;
            }
            if p.0 == who.0 {
                let hands = self.has(who, Rule::HandKeyPassing);
                if let Some(s) = hands.filter(|_| !self.has_key(p)) {
                    if self.may(who, s.ability, "hand over the key?")? {
                        self.fire(who, s.ability);
                        self.hand_over(who, p);
                    }
                }
            } else if let Some(s) = self.has(p, Rule::TollPoints) {
                if self.points(who) > 0 {
                    self.fire(p, s.ability);
                    self.pay(who, s.count());
                }
            }
        }
        Ok(())
    }

    /// What follows a move: more steps for it or for its allies.
    fn followed(&mut self, plan: &Plan, start: Option<usize>, mates: &[Who]) -> Res {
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
                    if let Some(m) =
                        self.pick(s.who, s.ability, "who rides along?", &mates, true)?
                    {
                        self.fire(s.who, s.ability);
                        self.jump(m, to, false)?;
                    }
                }
            }
        }
        // An ally it joins goes on.
        let relay = self.has(who, Rule::RelayMove);
        if let (Some(s), Some(&ally)) = (relay, self.mates(who).first()) {
            self.offer(s.by(), ally, steps)?;
        }
        if self.has_key(who) {
            for s in self.ours_on(who.0, Rule::FollowCarrier) {
                if s.who != who {
                    self.offer(s.by(), s.who, steps)?;
                }
            }
        }
        let six = plan.roll == AGAIN_ROLL;
        let ends = plan
            .by
            .and_then(|ability| ability.change(Rule::SixAsEndsRolls));
        if six && ends.is_some() {
            self.now.encore = false;
        }
        if let Some(s) = self.has(who, Rule::ShieldOnSix).filter(|_| six) {
            self.fire(s.who, s.ability);
            self.shield(who, s.ability);
        }
        if let Some(s) = self.has(who, Rule::BankOnSix).filter(|_| six) {
            self.fire(who, s.ability);
            self.now.encore = false;
            self.gain(who, s.count())?;
        }
        let spins = self.own(who, Rule::RollOnBonus);
        if let Some(s) = spins.filter(|_| plan.bonus && who.0 == self.turn) {
            self.fire(who, s.ability);
            self.now.extra.push(false);
        }
        // It can risk more steps.
        while let Some(s) = self.has(who, Rule::PushLuck).filter(|_| plan.roll > 0) {
            let text = format!("roll for {} more squares? A 1 sends it back", s.n);
            if !self.can_hop(who, s.n) || !self.may(s.who, s.ability, &text)? {
                break;
            }
            self.fire(s.who, s.ability);
            if self.die()? == 1 {
                let back =
                    self.now.memory.start[who.1].and_then(|p| self.board.track_index(who.0, p));
                match back.or(start) {
                    Some(cell) if self.has_room(who, cell) => {
                        self.jump(who, cell, false)?;
                    }
                    _ => {}
                }
                break;
            }
            self.hop(s.who, who, s.n, true)?;
        }
        Ok(())
    }

    // Moves that spend nothing.

    /// true if there is room for a pawn on a square of the track.
    pub(super) fn has_room(&self, who: Who, cell: usize) -> bool {
        let there = self.on_cell(cell);
        there.iter().filter(|&&p| p != who).count() < SQUARE_CAPACITY && self.can_stop(who, cell)
    }

    fn hop_plan(&self, who: Who, steps: i64, capture: bool, bonus: bool) -> Option<Plan> {
        if self.at_goal(who) || steps == 0 {
            return None;
        }
        let way = Way::hop(steps < 0, capture, bonus);
        let route = self.route(who, steps.abs(), way.clone());
        if route.is_some() || !bonus {
            return route.filter(|p| self.can_end(p));
        }
        let source = self.ours(who.0, Rule::BonusPassBarriers).next()?;
        let through = Way {
            through: true,
            used: vec![source.by()],
            ..way
        };
        let mut plan = self.route(who, steps.abs(), through)?;
        plan.by = Some(source.ability);
        self.can_end(&plan).then_some(plan)
    }

    pub(super) fn can_hop(&self, who: Who, steps: i64) -> bool {
        !self.under(Kind::NoMove, who) && self.hop_plan(who, steps, false, false).is_some()
    }

    /// Whether an ability can offer this bonus move to a pawn.
    pub(super) fn can_offer(&self, who: Who, steps: i64) -> bool {
        !self.under(Kind::NoMove, who) && self.hop_plan(who, steps, false, true).is_some()
    }

    /// Moves a pawn some squares, because of `by`, back if they are negative. A foe that cannot
    /// go all the way goes as far as it can. true if it moved.
    pub(super) fn hop(&mut self, by: Who, who: Who, steps: i64, capture: bool) -> Res<bool> {
        self.hop_with_bonus(by, who, steps, capture, false)
    }

    fn hop_with_bonus(
        &mut self,
        by: Who,
        who: Who,
        steps: i64,
        capture: bool,
        bonus: bool,
    ) -> Res<bool> {
        let foe = by.0 != who.0;
        let mut steps = steps;
        if self.at_home(who) || self.at_goal(who) {
            return Ok(false);
        }
        let mut plan = self.hop_plan(who, steps, capture, bonus);
        while foe && plan.is_none() && steps != 0 {
            steps -= steps.signum();
            plan = self.hop_plan(who, steps, capture, bonus);
        }
        let Some(plan) = plan else { return Ok(false) };
        self.travel(plan)?;
        Ok(true)
    }

    /// Offers a pawn some squares, if it can move them. They capture nothing.
    pub(super) fn offer(&mut self, by: (Who, AbilityRef), who: Who, steps: i64) -> Res<bool> {
        if !self.can_offer(who, steps) {
            return Ok(false);
        }
        let name = self.label(who, by.0 .0).to_lowercase();
        let way = if steps < 0 { "back " } else { "" };
        let text = format!("move {name} {way}{}?", steps.abs());
        if !self.may(by.0, by.1, &text)? {
            return Ok(false);
        }
        self.fire(by.0, by.1);
        self.hop_with_bonus(by.0, who, steps, false, true)
    }

    /// Offers some squares to any pawn of a team.
    pub(super) fn offer_any(&mut self, by: (Who, AbilityRef), steps: i64, capture: bool) -> Res {
        let player = by.0 .0;
        let mut pawns: Vec<Who> = self.of(player).collect();
        pawns.retain(|&p| self.can_hop(p, steps));
        let text = format!("who moves {steps}?");
        if let Some(who) = self.pick(by.0, by.1, &text, &pawns, true)? {
            self.hop(by.0, who, steps, capture)?;
        }
        Ok(())
    }

    /// Offers some squares to each ally of a pawn.
    pub(super) fn offer_all(&mut self, by: (Who, AbilityRef), steps: i64) -> Res {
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
            by: None,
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
