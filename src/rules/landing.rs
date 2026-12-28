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
            let (by, id) = (token.by, token.ability);
            let ours = by.0 == who.0;
            let mut gone = true;
            match id {
                450 if ours => {
                    if !self.team_key(who.0) || token.n + self.points(who) < KEY_POINTS {
                        self.fire(by, id);
                        self.take_points(who, token.n)?;
                    } else {
                        gone = false;
                    }
                }
                441 | 497 | 534 if ours => {
                    if self.team_key(who.0) {
                        gone = false;
                    } else {
                        self.fire(by, id);
                        self.news.push("picked the key up".into());
                        self.take_key(who)?;
                    }
                }
                450 => {}
                441 | 497 | 534 => {
                    self.news.push("destroyed the key left there".into());
                    self.key_gone(by.0);
                }
                173 if !ours && self.is_lone(who) => {
                    self.fire(by, id);
                    self.strike(who)?;
                }
                934 if !ours => {
                    self.fire(by, id);
                    self.strike(who)?;
                }
                301 if !ours => {
                    self.fire(by, id);
                    let n = self.points(who);
                    self.pay(who, n);
                }
                950 if !ours => self.stun(by, id, who),
                823 if who == by && !self.team_key(who.0) => {
                    self.fire(by, id);
                    self.gain(who, 3)?;
                    let mut cells: Vec<usize> = (0..self.ring())
                        .filter(|&c| self.is_safe(c) && c != cell)
                        .collect();
                    cells.retain(|&c| self.gap(c, cell) <= 12);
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
            match id {
                931 => {
                    let mut others = self.tokens.clone();
                    others.retain(|t| t.ability == 931 && t.by == by && t.cell != cell);
                    if let Some(other) = others.first() {
                        if self.has_room(who, other.cell)
                            && self.may(who, 931, "jump to the other end?")?
                        {
                            self.fire(by, id);
                            // It does not jump back at once.
                            let depth = std::mem::replace(&mut self.depth, MAX_DEPTH + 1);
                            self.jump(who, other.cell, false)?;
                            self.depth = depth;
                        }
                    }
                }
                932 if ours => {
                    self.fire(by, id);
                    self.hop((by, id), who, 3, false)?;
                }
                933 if !ours => {
                    self.fire(by, id);
                    self.hop((by, id), who, -2, false)?;
                }
                939 if self.points(who) > 0 => {
                    self.fire(by, id);
                    let n = self.points(who);
                    self.pay(who, n);
                }
                946 if ours && who.0 == self.turn && self.own(by, 946) => {
                    self.fire(by, id);
                    self.extra.push(false);
                }
                949 if ours && !self.has_key(who) => {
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
        if safe && self.has(who, 307) && who.0 == self.turn {
            self.fire(who, 307);
            self.extra.push(false);
        }
        if safe && self.has(who, 303) {
            let mut others = self.allies(who);
            others.retain(|&a| self.can_hop(a, 1));
            if let Some(a) = self.pick(who, 303, "who moves 1?", &others, true)? {
                self.fire(who, 303);
                self.hop((who, 303), a, 1, false)?;
            }
        }
        if !safe && self.has(who, 298) && self.is_safe(self.shift(cell, 1)) {
            self.offer((who, 298), who, 1)?;
        }
        if self.has(who, 53) {
            let mut near = self.allies_near(who, 3);
            near.retain(|&a| !self.with(a, who));
            let at = self.cell(who);
            if let Some(at) = at.filter(|&at| self.on_cell(at).len() < SQUARE_CAPACITY) {
                if let Some(a) = self.pick(who, 53, "who joins it?", &near, true)? {
                    self.fire(who, 53);
                    self.jump(a, at, false)?;
                }
            }
        }
        if self.has(who, 178) {
            for step in [1, -1] {
                let at = self.cell(who).unwrap_or(cell);
                let (near, far) = (self.shift(at, step), self.shift(at, 2 * step));
                let ally = self.on_cell(far).iter().any(|p| p.0 == who.0 && *p != who);
                if let ([foe], true) = (&self.on_cell(near)[..], ally && !self.is_safe(near)) {
                    if foe.0 != who.0 {
                        self.fire(who, 178);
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
                .filter(|e| step == 1 || e.ability == 180)
                .map(|e| (e.by, e.ability));
            let spotter = self
                .on(881)
                .into_iter()
                .find(|&w| w.0 == who.0 && w != who && self.next_to(w, foe))
                .map(|w| (w, 881))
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
            for w in self.any(919) {
                if w.0 == who.0 {
                    self.fire(w, 919);
                    self.extra.push(false);
                }
            }
        }
        for w in self.on(903) {
            if w.0 == who.0 && w != who && !self.with(w, who) && self.near(w, who, 2) {
                if let Some(cell) = self.cell(w).filter(|&c| self.has_room(who, c)) {
                    if self.may(w, 903, "slide it onto this pawn's square?")? {
                        self.fire(w, 903);
                        self.jump(who, cell, false)?;
                    }
                }
            }
        }
        // A foe between two pawns.
        for w in self.on(922) {
            for step in [1, -1] {
                let Some(at) = self.cell(w) else { continue };
                let foes = self.on_cell(self.shift(at, step));
                let ally = self.on_cell(self.shift(at, 2 * step));
                if let [foe] = foes[..] {
                    if foe.0 != w.0 && ally.iter().any(|p| p.0 == w.0 && *p != w) && w.0 == who.0 {
                        self.fire(w, 922);
                        self.hop((w, 922), foe, -2, false)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The abilities of the foes of the pawn that has moved.
    fn foe_landing(&mut self, who: Who) -> Res {
        let foes = |game: &Self, id: u16| {
            let mut pawns = game.on(id);
            pawns.retain(|w| w.0 != who.0);
            pawns
        };
        // They can send it away, so each looks again at where it is.
        for w in foes(self, 170) {
            if self.is_lone(who) && self.ahead(w, who) == Some(1) && self.is_exposed(who, w) {
                self.fire(w, 170);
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
        for w in foes(self, 806) {
            if self.next_to(w, who) && self.is_loaded(who) {
                self.fire(w, 806);
                self.strike(who)?;
            }
        }
        for w in foes(self, 890) {
            if self.ahead(who, w).is_some_and(|d| d > 0 && d <= 3) {
                // At the end of the turn.
                self.set(w, 890, 1);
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
        for w in self.on(640) {
            let ahead = self.cell(w).map(|c| self.dist(c, gate));
            // Once against each team.
            let teams = self.var(w, 640);
            let bit = 1_i64 << (who.0 % 63);
            if w.0 == who.0 || ahead.is_none_or(|d| d > 6) || teams & bit != 0 {
                continue;
            }
            self.set(w, 640, teams | bit);
            self.fire(w, 640);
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
        let friends = |game: &Self, id: u16| {
            let mut pawns = game.on(id);
            pawns.retain(|&w| w.0 == team && w != who);
            pawns
        };
        self.pawn_mut(who).points = 0;
        let carrier = self.has_key(who);
        if carrier {
            self.pawn_mut(who).has_key = false;
            self.news.push("used the key".into());
            self.key_gone(team);
            for w in friends(self, 645) {
                self.fire(w, 645);
                self.gain(w, 3)?;
            }
            for w in self.any(654) {
                if w.0 == team && team == self.turn {
                    self.fire(w, 654);
                    self.extra.push(false);
                }
            }
            for w in friends(self, 660) {
                self.offer((w, 660), w, 1)?;
                self.offer_all((w, 660), 1)?;
            }
        }
        Ok(())
    }

    /// A pawn has got to the goal.
    pub(super) fn arrived(&mut self, who: Who, plan: &Plan) -> Res {
        let team = who.0;
        self.news.push("got a pawn to the goal".into());
        self.pawn_mut(who).points = 0;
        let own = |game: &Self, id: u16| game.own(who, id);
        let allies = self.allies(who);
        let free = !self.team_key(team);
        if own(self, 711) && free {
            if let Some(a) = self.pick(who, 711, "who gets 5 points?", &allies, false)? {
                self.fire(who, 711);
                self.gain(a, 5)?;
            }
        }
        if own(self, 212) {
            self.fire(who, 212);
            self.lower_cost(team, 12);
        }
        if team == self.turn && own(self, 714) {
            self.fire(who, 714);
            self.extra.push(false);
        }
        // The other teams.
        for w in self.any(237) {
            if w.0 != team {
                self.fire(w, 237);
                self.offer_any((w, 237), 5, true)?;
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
