//! What happens where a move ends: on a square, in the hallway or at the goal.

use super::ask::Res;
use super::changes::{Marker, Rule};
use super::effects::{Kind, Token};
use super::model::{Who, CAPTURE_BONUS, GOAL_BONUS, SQUARE_CAPACITY};
use super::moves::Plan;
use super::query::Source;
use super::turn_state::Bonus;
use super::Match;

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
            let (by, ability) = (token.by, token.ability);
            let ours = by.0 == who.0;
            let mut gone = true;
            match marker {
                Marker::Key if ours => {
                    if self.team_key(who.0) {
                        gone = false;
                    } else {
                        self.tell(by, ability);
                        self.take_key(who);
                    }
                }
                Marker::Key => {
                    self.key_destroyed(by.0);
                }
                Marker::Snare if !ours && self.is_lone(who) => {
                    self.tell(by, ability);
                    self.strike(who)?;
                }
                Marker::Net if !ours => self.stun(by, ability, who),
                Marker::Treasure { points, reach } if who == by && !self.team_key(who.0) => {
                    self.tell(by, ability);
                    self.gain(who, points)?;
                    let mut cells: Vec<usize> = (0..self.ring())
                        .filter(|&c| self.is_safe(c) && c != cell)
                        .collect();
                    cells.retain(|&c| self.gap(c, cell) <= reach);
                    if let Some(next) =
                        self.pick_cell(by, ability, "where does the mark go?", &cells)?
                    {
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
                    others.retain(|t| t.ability == ability && t.by == by && t.cell != cell);
                    if let Some(other) = others.first() {
                        if self.has_room(who, other.cell)
                            && self.may(who, ability, "jump to the other end?")?
                        {
                            self.tell(by, ability);
                            // It does not jump back at once.
                            let depth = std::mem::replace(&mut self.depth, MAX_DEPTH + 1);
                            self.jump(who, other.cell, false)?;
                            self.depth = depth;
                        }
                    }
                }
                Marker::Fire if self.points(who) > 0 => {
                    self.tell(by, ability);
                    let n = self.points(who);
                    self.pay(who, n);
                }
                Marker::Roll if ours && who.0 == self.turn && self.works(by, ability) => {
                    self.tell(by, ability);
                    self.now.extra.push(false);
                }
                Marker::Shield if ours && !self.has_key(who) => {
                    self.tell(by, ability);
                    self.shield(who, ability);
                }
                _ => {}
            }
        }
        Ok(())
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
            self.fire(who, s.ability);
            self.now.extra.push(false);
        }
        if let Some(s) = self.has(who, Rule::Portal).filter(|_| self.is_start(cell)) {
            let starts = (0..self.pawns.len()).map(|p| self.start(p));
            let next = starts
                .filter(|&c| c != cell)
                .min_by_key(|&c| self.dist(cell, c));
            if let Some(next) = next.filter(|&c| self.has_room(who, c)) {
                if self.may(s.who, s.ability, "jump to the next start square?")? {
                    self.fire(s.who, s.ability);
                    self.jump(who, next, false)?;
                }
            }
        }
        if let Some(s) = self.has(who, Rule::AttractAlly) {
            let mut near = self.allies_near(who, s.reach);
            near.retain(|&a| !self.with(a, who));
            let at = self.cell(who);
            if let Some(at) = at.filter(|&at| self.on_cell(at).len() < SQUARE_CAPACITY) {
                if let Some(a) = self.pick(who, s.ability, "who joins it?", &near, true)? {
                    self.fire(s.who, s.ability);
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
                        self.fire(s.who, s.ability);
                        self.strike(*foe)?;
                    }
                }
            }
        }
        // Foes one square away from where it stops.
        let captured = self.now.memory.captors.contains(&who.1) && who.0 == self.turn;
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
            if let (Some((w, ability)), false) = (prey, safe) {
                self.fire(w, ability);
                self.strike(foe)?;
                self.now.memory.captors.insert(who.1);
            }
        }
        Ok(())
    }

    /// The abilities of the allies of the pawn that has moved.
    fn ally_landing(&mut self, who: Who) -> Res {
        if !self.mates(who).is_empty() && who.0 == self.turn {
            for s in self.ours(who.0, Rule::RollOnMeeting) {
                self.fire(s.who, s.ability);
                self.now.extra.push(false);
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
                self.fire(w, s.ability);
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
                self.fire(s.who, s.ability);
                self.strike(who)?;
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
            let teams = self.var(w, s.ability);
            let bit = 1_i64 << (who.0 % 63);
            if ahead.is_none_or(|d| d > s.reach) || teams & bit != 0 {
                continue;
            }
            self.set(w, s.ability, teams | bit);
            self.fire(w, s.ability);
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
            self.key_gone(team);
            for s in self.ours(team, Rule::RollOnEntry) {
                if team == self.turn {
                    self.fire(s.who, s.ability);
                    self.now.extra.push(false);
                }
            }
            for s in self.ours_on(team, Rule::GateOnEntry) {
                let gate = self.gate(team);
                if self.cell(s.who) != Some(gate)
                    && self.has_room(s.who, gate)
                    && self.may(s.who, s.ability, "move to the hallway entrance?")?
                {
                    self.fire(s.who, s.ability);
                    self.jump(s.who, gate, false)?;
                }
            }
            if let Some(s) = self.own(who, Rule::MoveOnOwnEntry) {
                self.fire(who, s.ability);
                self.offer_any(s.by(), s.n, true)?;
            }
        }
        Ok(())
    }

    /// A pawn has got to the goal.
    pub(super) fn arrived(&mut self, who: Who, plan: &Plan) -> Res {
        let team = who.0;
        self.pawn_mut(who).points = 0;
        let allies = self.allies(who);
        if let Some(s) = self.own(who, Rule::PointsAtGoal) {
            let text = format!("who gets {} points?", s.n);
            if let Some(a) = self.pick(who, s.ability, &text, &allies, false)? {
                self.fire(who, s.ability);
                self.gain(a, s.count())?;
            }
        }
        let turn = team == self.turn;
        if let Some(s) = self.own(who, Rule::RollAtGoal).filter(|_| turn) {
            self.fire(who, s.ability);
            self.now.extra.push(false);
        }
        if let Some(s) = self.own(who, Rule::ShieldAtGoal) {
            self.fire(who, s.ability);
            for p in self.team_on(team) {
                self.shield(p, s.ability);
            }
        }
        if let Some(s) = self.own(who, Rule::PushAtGoal) {
            let mut foes = self.foes(team);
            foes.retain(|&f| self.can_target(who, f));
            let text = format!("who moves {} back?", s.n);
            if let Some(f) = self.pick(who, s.ability, &text, &foes, false)? {
                self.fire(who, s.ability);
                self.hop(s.who, f, -s.n, false)?;
            }
        }
        if let Some(s) = self.own(who, Rule::Bequest) {
            let mut heirs: Vec<Who> = self.of(team).collect();
            heirs.retain(|&p| !self.at_goal(p));
            if let Some(heir) =
                self.pick(who, s.ability, "who gets another ability?", &heirs, false)?
            {
                if let Some(ability) = self.pick_unpicked(who, s.ability)? {
                    self.fire(who, s.ability);
                    let mut kit = self.kit(heir).to_vec();
                    kit.push(ability);
                    self.abilities.set_kit(heir, kit);
                }
            }
        }
        // The bonus.
        let more = self.own(who, Rule::GoalBonus);
        if let Some(s) = more {
            self.fire(who, s.ability);
        }
        let bonus = Bonus {
            n: more.map_or(GOAL_BONUS, Source::count),
            earner: who.1,
            capture: false,
            own: false,
        };
        debug_assert!(plan.to == self.board.trip_length());
        self.award(team, bonus)
    }
}
