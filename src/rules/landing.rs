//! What happens where a move ends: on a square, in the hallway or at the goal.

use super::moves::Plan;
use super::*;

/// Markers can move a pawn onto more markers, but not more times than this.
const MAX_DEPTH: u32 = 8;

impl Match {
    /// What the square a pawn has just stopped on does to it, and the pawns
    /// around.
    pub(super) fn landed(&mut self, who: Who, plan: Option<&Plan>) -> Res {
        self.step_on_tokens(who)?;
        let main = plan.is_some_and(|p| p.main);
        if !main || self.cell(who).is_none() {
            return Ok(());
        }
        self.own_landing(who)?;
        self.ally_landing(who)?;
        self.foe_landing(who)
    }

    fn step_on_tokens(&mut self, who: Who) -> Res {
        let Some(cell) = self.cell(who) else {
            return Ok(());
        };
        if self.depth > MAX_DEPTH {
            return Ok(());
        }
        let here: Vec<Token> = self
            .tokens
            .iter()
            .copied()
            .filter(|t| t.cell == cell)
            .collect();
        for token in here {
            if self.cell(who) != Some(cell) {
                return Ok(());
            }
            let Some(marker) = token.marker() else {
                continue;
            };
            let (by, id) = (token.by, token.ability);
            let ours = by.0 == who.0;
            let mut gone = true;
            match marker {
                Marker::Points if ours => {
                    if !self.team_key(who.0) || token.n + self.points(who) < KEY_POINTS {
                        self.fire(by, id);
                        self.take_points(who, token.n)?;
                    } else {
                        gone = false;
                    }
                }
                Marker::Points => {}
                Marker::Key if ours => {
                    if self.team_key(who.0) {
                        gone = false;
                    } else {
                        self.fire(by, id);
                        self.news.push("picked the key up".into());
                        self.take_key(who)?;
                    }
                }
                Marker::Key => {
                    self.news.push("destroyed the key left there".into());
                    self.key_gone(by.0);
                }
                Marker::Snare if !ours && self.is_lone(who) => {
                    self.fire(by, id);
                    self.strike(who)?;
                }
                Marker::Pit if !ours => {
                    self.fire(by, id);
                    self.strike(who)?;
                }
                Marker::Thief if !ours => {
                    self.fire(by, id);
                    let n = self.points(who);
                    self.pay(who, n);
                }
                Marker::Net if !ours => self.stun(by, id, who),
                Marker::Treasure { points, reach } if who == by && !self.team_key(who.0) => {
                    self.fire(by, id);
                    self.gain(who, points)?;
                    let mut cells: Vec<usize> = (0..self.ring())
                        .filter(|&c| self.is_safe(c) && c != cell)
                        .collect();
                    cells.retain(|&c| self.gap(c, cell) <= reach);
                    if let Some(next) = self.pick_cell(by, id, "where does the mark go?", &cells)? {
                        self.tokens.push(Token {
                            cell: next,
                            ..token
                        });
                    }
                }
                _ => gone = false,
            }
            if gone {
                if let Some(i) = self.tokens.iter().position(|t| *t == token) {
                    self.tokens.remove(i);
                }
                continue;
            }
            // Those that stay.
            match marker {
                Marker::Wormhole => {
                    let mut others = self.tokens.clone();
                    others.retain(|t| t.ability == id && t.by == by && t.cell != cell);
                    if let Some(other) = others.first() {
                        if self.has_room(who, other.cell)
                            && self.may(who, id, "jump to the other end?")?
                        {
                            self.fire(by, id);
                            // It does not jump back at once.
                            let depth = std::mem::replace(&mut self.depth, MAX_DEPTH + 1);
                            self.jump(who, other.cell, false)?;
                            self.depth = depth;
                        }
                    }
                }
                Marker::Boost(steps) if ours => {
                    self.fire(by, id);
                    self.hop((by, id), who, steps, false)?;
                }
                Marker::Slip(steps) if !ours => {
                    self.fire(by, id);
                    self.hop((by, id), who, steps, false)?;
                }
                Marker::Fire if self.points(who) > 0 => {
                    self.fire(by, id);
                    let n = self.points(who);
                    self.pay(who, n);
                }
                Marker::Roll if ours && who.0 == self.turn && self.works(by, id) => {
                    self.fire(by, id);
                    self.extra.push(false);
                }
                Marker::Shield if ours && !self.has_key(who) => {
                    self.fire(by, id);
                    self.shield(who, id);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Points a pawn finds. With a key in the team they cannot make another.
    fn take_points(&mut self, who: Who, n: u32) -> Res {
        if self.team_key(who.0) {
            self.pawn_mut(who).points += n;
            return Ok(());
        }
        self.deposit(who, n)
    }

    /// The abilities of the pawn that has moved.
    fn own_landing(&mut self, who: Who) -> Res {
        let Some(cell) = self.cell(who) else {
            return Ok(());
        };
        let safe = self.is_safe(cell);
        if let Some(s) = self
            .has(who, Rule::RollOnSafe)
            .filter(|_| safe && who.0 == self.turn)
        {
            self.fire(who, s.id);
            self.extra.push(false);
        }
        if let Some(s) = self.has(who, Rule::MoveAllyOnSafe).filter(|_| safe) {
            let mut others = self.allies(who);
            others.retain(|&a| self.can_hop(a, s.n));
            let text = format!("who moves {}?", s.n);
            if let Some(a) = self.pick(who, s.id, &text, &others, true)? {
                self.fire(who, s.id);
                self.hop(s.by(), a, s.n, false)?;
            }
        }
        if let Some(s) = self.has(who, Rule::StepToSafe).filter(|_| !safe) {
            if self.is_safe(self.shift(cell, s.n)) {
                self.offer(s.by(), who, s.n)?;
            }
        }
        if let Some(s) = self.has(who, Rule::AttractAlly) {
            let mut near = self.allies_near(who, s.reach);
            near.retain(|&a| !self.with(a, who));
            let at = self.cell(who);
            if let Some(at) = at.filter(|&at| self.on_cell(at).len() < SQUARE_CAPACITY) {
                if let Some(a) = self.pick(who, s.id, "who joins it?", &near, true)? {
                    self.fire(who, s.id);
                    self.jump(a, at, false)?;
                }
            }
        }
        if let Some(s) = self.has(who, Rule::Pincer) {
            for step in [1, -1] {
                let at = self.cell(who).unwrap_or(cell);
                let (near, far) = (self.shift(at, step), self.shift(at, 2 * step));
                let ally = self.on_cell(far).iter().any(|p| p.0 == who.0 && *p != who);
                if let ([foe], true) = (&self.on_cell(near)[..], ally && !self.is_safe(near)) {
                    if foe.0 != who.0 {
                        self.fire(who, s.id);
                        self.strike(*foe)?;
                    }
                }
            }
        }
        // Foes one square away from where it stops.
        let captured = self.memory.captors.contains(&who.1) && who.0 == self.turn;
        let Some(cell) = self.cell(who).filter(|_| !captured) else {
            return Ok(());
        };
        for step in [1, -1] {
            let next = self.on_cell(self.shift(cell, step));
            let [foe] = next[..] else { continue };
            if foe.0 == who.0 || self.under(Kind::Shield, foe) {
                continue;
            }
            let safe = self.on_safe(foe) && !self.has_key(foe);
            let prey = self
                .effects
                .iter()
                .find(|e| e.kind == Kind::Prey && e.who == foe && e.by.0 == who.0)
                .map(|e| (e.by, e.ability));
            let spotter = self
                .ours_on(who.0, Rule::Spotter)
                .find(|s| s.who != who && self.next_to(s.who, foe))
                .map(Source::by)
                .filter(|_| step == 1);
            if let (Some((w, id)), false) = (prey.or(spotter), safe) {
                self.fire(w, id);
                self.strike(foe)?;
                self.memory.captors.insert(who.1);
            }
        }
        Ok(())
    }

    /// The abilities of the allies of the pawn that has moved.
    fn ally_landing(&mut self, who: Who) -> Res {
        if !self.mates(who).is_empty() && who.0 == self.turn {
            for s in self.ours(who.0, Rule::RollOnMeeting) {
                self.fire(s.who, s.id);
                self.extra.push(false);
            }
        }
        for s in self.ours_on(who.0, Rule::SlideHere) {
            let w = s.who;
            if w != who && !self.with(w, who) && self.near(w, who, s.reach) {
                if let Some(cell) = self.cell(w).filter(|&c| self.has_room(who, c)) {
                    if self.may(w, s.id, "slide it onto this pawn's square?")? {
                        self.fire(w, s.id);
                        self.jump(who, cell, false)?;
                    }
                }
            }
        }
        // A foe between two pawns.
        for s in self.ours_on(who.0, Rule::Squeeze) {
            let w = s.who;
            for step in [1, -1] {
                let Some(at) = self.cell(w) else { continue };
                let foes = self.on_cell(self.shift(at, step));
                let ally = self.on_cell(self.shift(at, 2 * step));
                if let [foe] = foes[..] {
                    if foe.0 != w.0 && ally.iter().any(|p| p.0 == w.0 && *p != w) {
                        self.fire(w, s.id);
                        self.hop(s.by(), foe, -s.n, false)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The abilities of the foes of the pawn that has moved.
    fn foe_landing(&mut self, who: Who) -> Res {
        // They can send it away, so each looks again at where it is.
        for s in self.theirs_on(who.0, Rule::Ambush) {
            let w = s.who;
            if self.is_lone(who) && self.ahead(w, who) == Some(1) && self.is_exposed(who, w) {
                self.fire(w, s.id);
                let cell = self.cell(who);
                if self.strike(who)? {
                    if let Some(cell) = cell {
                        self.jump(w, cell, false)?;
                    }
                    let bonus = Bonus {
                        n: CAPTURE_BONUS,
                        earner: w.1,
                        capture: true,
                        own: false,
                    };
                    self.award(w.0, bonus)?;
                }
            }
        }
        for s in self.theirs_on(who.0, Rule::LoadedTrap) {
            if self.next_to(s.who, who) && self.is_loaded(who) {
                self.fire(s.who, s.id);
                self.strike(who)?;
            }
        }
        for s in self.theirs_on(who.0, Rule::StepWhenChased) {
            if self
                .ahead(who, s.who)
                .is_some_and(|d| d > 0 && d <= s.reach)
            {
                // At the end of the turn.
                self.set(s.who, s.id, 1);
            }
        }
        Ok(())
    }

    /// true if a pawn can be captured where it is by another one next to it.
    fn is_exposed(&self, foe: Who, who: Who) -> bool {
        self.cell(foe)
            .is_some_and(|c| self.is_open(foe, who, c).is_some())
            && !self.under(Kind::Shield, foe)
    }

    /// Foes that try to keep a carrier out of its hallway. true if it stays
    /// outside.
    pub(super) fn warden(&mut self, who: Who, plan: &mut Plan) -> Res<bool> {
        let gate = self.gate(who.0);
        for s in self.theirs_on(who.0, Rule::GateDuel) {
            let w = s.who;
            let ahead = self.cell(w).map(|c| self.dist(c, gate));
            // Once against each team.
            let teams = self.var(w, s.id);
            let bit = 1_i64 << (who.0 % 63);
            if ahead.is_none_or(|d| d > s.reach) || teams & bit != 0 {
                continue;
            }
            self.set(w, s.id, teams | bit);
            self.fire(w, s.id);
            self.dueled = true;
            if self.die()? > self.die()? {
                self.lose_key(who)?;
                let entry = self.board.entry_steps();
                while plan.to > entry && !plan.path.is_empty() {
                    self.shorten(plan);
                }
                while !plan.path.is_empty() && !self.can_end(plan) {
                    self.shorten(plan);
                }
                if !plan.path.is_empty() {
                    self.put(who, Some(plan.to), &plan.path);
                }
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// A pawn has gone into its hallway: the gate closes behind it.
    pub(super) fn entered(&mut self, who: Who) -> Res {
        let team = who.0;
        self.pawn_mut(who).points = 0;
        let carrier = self.has_key(who);
        if carrier {
            self.pawn_mut(who).has_key = false;
            self.news.push("used the key".into());
            self.key_gone(team);
            // The pawn itself is no longer on the track.
            for s in self.ours_on(team, Rule::PointsOnEntry) {
                self.fire(s.who, s.id);
                self.gain(s.who, s.count())?;
            }
            for s in self.ours(team, Rule::RollOnEntry) {
                if team == self.turn {
                    self.fire(s.who, s.id);
                    self.extra.push(false);
                }
            }
            for s in self.ours_on(team, Rule::MoveOnEntry) {
                self.offer(s.by(), s.who, s.n)?;
                self.offer_all(s.by(), s.n)?;
            }
        }
        Ok(())
    }

    /// A pawn has got to the goal.
    pub(super) fn arrived(&mut self, who: Who, plan: &Plan) -> Res {
        let team = who.0;
        self.news.push("got a pawn to the goal".into());
        self.pawn_mut(who).points = 0;
        let allies = self.allies(who);
        if let Some(s) = self.own(who, Rule::PointsAtGoal) {
            let text = format!("who gets {} points?", s.n);
            if let Some(a) = self.pick(who, s.id, &text, &allies, false)? {
                self.fire(who, s.id);
                self.gain(a, s.count())?;
            }
        }
        if let Some(s) = self.own(who, Rule::KeyCostAtGoal) {
            self.fire(who, s.id);
            self.lower_cost(team, s.count());
        }
        let turn = team == self.turn;
        if let Some(s) = self.own(who, Rule::RollAtGoal).filter(|_| turn) {
            self.fire(who, s.id);
            self.extra.push(false);
        }
        // The other teams.
        for s in self.any(Rule::MoveOnFoeGoal) {
            if s.who.0 != team {
                self.fire(s.who, s.id);
                self.offer_any(s.by(), s.n, true)?;
            }
        }
        // The bonus.
        let bonus = Bonus {
            n: GOAL_BONUS,
            earner: who.1,
            capture: false,
            own: false,
        };
        debug_assert!(plan.to == self.board.trip_length());
        self.award(team, bonus)
    }
}
