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
            // A foe's marker does nothing to some pawns.
            if !ours
                && self.is_proof(who)
                && ![254, 441, 450, 493, 497, 534, 621, 935].contains(&id)
            {
                continue;
            }
            match id {
                254 | 450 | 493 | 621 if ours => {
                    if !self.team_key(who.0) || token.n + self.points(who) < KEY_POINTS {
                        self.fire(by, id);
                        self.take_points(who, token.n)?;
                    } else {
                        gone = false;
                    }
                }
                935 => {
                    self.fire(by, id);
                    self.gain((who, 935), who, token.n)?;
                }
                441 | 497 | 534 if ours => {
                    if self.team_key(who.0) || self.own(who, 60) || self.own(who, 395) {
                        gone = false;
                    } else {
                        self.fire(by, id);
                        self.news.push("picked the key up".into());
                        self.take_key(who)?;
                    }
                }
                254 | 450 | 493 | 621 => {}
                441 | 497 | 534 => {
                    self.news.push("destroyed the key left there".into());
                    self.key_gone(by.0);
                }
                173 if !ours && self.is_lone(who) => {
                    self.fire(by, id);
                    self.strike(by, id, who)?;
                }
                934 if !ours => {
                    self.fire(by, id);
                    self.strike(by, id, who)?;
                }
                870 if !ours => {
                    self.fire(by, id);
                    self.hop((by, id), who, -3, false)?;
                }
                301 if !ours => {
                    self.fire(by, id);
                    let n = self.points(who);
                    self.lose((by, id), who, n)?;
                }
                950 if !ours => self.stun(by, id, who)?,
                823 if who == by && !self.team_key(who.0) => {
                    self.fire(by, id);
                    self.gain((by, id), who, 3)?;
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
                945 if !ours && token.n == 1 => {
                    self.fire(by, id);
                    self.hop((by, id), who, -2, false)?;
                }
                939 if self.points(who) > 0 => {
                    self.fire(by, id);
                    let n = self.points(who);
                    self.lose((by, id), who, n)?;
                }
                942 => {
                    self.fire(by, id);
                    self.hop((by, id), who, 2, false)?;
                }
                946 if ours && who.0 == self.turn && self.own(by, 946) => {
                    self.fire(by, id);
                    self.extra.push(false);
                }
                949 if ours && !self.has_key(who) => {
                    self.fire(by, id);
                    self.shield(who, id);
                }
                951 if !ours => {
                    self.fire(by, id);
                    self.offer_any((by, id), 2, false)?;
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
        self.deposit(who, n, None)
    }

    /// The abilities of the pawn that has moved.
    fn own_landing(&mut self, who: Who) -> Res {
        let Some(cell) = self.cell(who) else {
            return Ok(());
        };
        let safe = self.is_safe(cell);
        let mates = self.mates(who);
        if safe && self.has(who, 287) && !self.team_key(who.0) {
            self.fire(who, 287);
            self.gain((who, 287), who, 1)?;
        }
        if safe && self.has(who, 307) && who.0 == self.turn {
            self.fire(who, 307);
            self.extra.push(false);
        }
        if safe && self.has(who, 288) {
            let foes: Vec<Who> = self
                .on_cell(cell)
                .into_iter()
                .filter(|p| p.0 != who.0)
                .collect();
            if let [foe] = foes[..] {
                self.fire(who, 288);
                self.hop((who, 288), foe, 1, false)?;
            }
        }
        if safe && self.has(who, 73) {
            for f in self.foes_near(who, 1) {
                if self.next_to(f, who) && self.is_lone(f) {
                    self.fire(who, 73);
                    self.hop((who, 73), f, -1, false)?;
                }
            }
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
        if self.is_barrier(&self.on_cell(cell)) && self.has(who, 330) {
            let mut others = self.allies(who);
            others.retain(|&a| !self.with(a, who) && self.can_hop(a, 2));
            if let Some(a) = self.pick(who, 330, "who moves 2?", &others, true)? {
                self.fire(who, 330);
                self.hop((who, 330), a, 2, false)?;
            }
        }
        if let (Some(&mate), true) = (mates.first(), self.has(who, 799)) {
            if !self.team_key(who.0) {
                self.fire(who, 799);
                self.gain((who, 799), mate, 1)?;
            }
        }
        if let Some(&mate) = mates.first() {
            if self.has(who, 54) {
                if let Stage::Spend { value, .. } = self.stage {
                    self.offer((who, 54), mate, i64::from(value))?;
                }
            }
        }
        if self.is_start(cell) && self.has(who, 58) && !self.has_key(who) {
            let next = (1..self.ring() as i64)
                .map(|n| self.shift(cell, n))
                .find(|&c| self.is_start(c));
            if let Some(next) = next.filter(|&c| self.has_room(who, c)) {
                if self.may(who, 58, "jump to the next start?")? {
                    self.fire(who, 58);
                    self.jump(who, next, false)?;
                }
            }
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
                        self.strike(who, 178, *foe)?;
                    }
                }
            }
        }
        if self.has(who, 843) {
            for f in self.foes_near(who, 1) {
                if self.next_to(f, who) && self.is_lone(f) {
                    let ahead = self.ahead(who, f) == Some(1);
                    self.fire(who, 843);
                    self.hop((who, 843), f, if ahead { 1 } else { -1 }, false)?;
                }
            }
        }
        if self.pawn(who).progress == Some(self.board.entry_steps())
            && self.has(who, 663)
            && !self.has_key(who)
        {
            self.fire(who, 663);
            self.set(who, 663, i64::from(self.turns[who.0]) + 1);
        }
        // Foes one square away from where it stops.
        let captured = self.memory.captors.contains(&who.1) && who.0 == self.turn;
        let Some(cell) = self.cell(who).filter(|_| !captured) else {
            return Ok(());
        };
        let own = self.has(who, 803);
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
            let own = (own && step == 1 && self.is_loaded(foe)).then_some((who, 803));
            if let (Some((w, id)), false) = (prey.or(spotter).or(own), safe) {
                self.fire(w, id);
                self.strike(w, id, foe)?;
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
        if self.has_key(who) && self.on_safe(who) {
            for w in self.on(286) {
                if w.0 == who.0 && self.with(w, who) {
                    self.fire(w, 286);
                    self.shield(who, 286);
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
        if self.is_proof(who) {
            return Ok(());
        }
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
                if self.strike(w, 170, who)? {
                    if let Some(cell) = cell {
                        self.jump(w, cell, false)?;
                    }
                    let bonus = Bonus {
                        n: CAPTURE_BONUS,
                        earner: w.1,
                        capture: true,
                        own: false,
                    };
                    self.award(w.0, bonus, cell)?;
                }
            }
        }
        for w in foes(self, 464) {
            if self.is_lone(who) && self.has_key(w) && self.ahead(who, w) == Some(1) {
                self.fire(w, 464);
                self.strike(w, 464, who)?;
            }
        }
        for w in foes(self, 806) {
            if self.next_to(w, who) && self.is_loaded(who) {
                self.fire(w, 806);
                self.strike(w, 806, who)?;
            }
        }
        for w in foes(self, 746) {
            if self.next_to(w, who) && self.points(w) > 0 && self.points(who) > 0 {
                self.fire(w, 746);
                let taken = self.lose((w, 746), who, 1)?;
                self.gain((w, 746), w, taken)?;
            }
        }
        for w in foes(self, 331) {
            if self.in_barrier(w) && self.ahead(who, w) == Some(1) && self.points(who) > 0 {
                self.fire(w, 331);
                self.lose((w, 331), who, 1)?;
            }
        }
        for w in foes(self, 84) {
            if self.with(w, who) {
                self.set(who, 84, self.code(w));
            }
        }
        for w in foes(self, 842) {
            if self.next_to(w, who) && self.is_lone(who) {
                let away = if self.ahead(w, who) == Some(1) { -1 } else { 1 };
                self.offer((w, 842), w, away)?;
            }
        }
        for w in foes(self, 158) {
            if let Some(c) = self.carrier_of(w.0) {
                if self.ahead(who, c).is_some_and(|d| d > 0 && d <= 6) {
                    self.offer((w, 158), c, 1)?;
                }
            }
        }
        for w in foes(self, 890) {
            if self.ahead(who, w).is_some_and(|d| d > 0 && d <= 3) {
                // At the end of the turn.
                self.set(w, 890, 1);
            }
        }
        for w in foes(self, 526) {
            let Some(c) = self.carrier_of(w.0) else {
                continue;
            };
            if c != w
                && self.near(c, who, 3)
                && self.may(w, 526, "pass the key to this pawn with a new roll?")?
            {
                self.fire(w, 526);
                let value = self.die()?;
                self.offer_throw(c, value, 526, Some(w))?;
            }
        }
        if self
            .cell(who)
            .is_some_and(|c| (0..self.pawns.len()).any(|p| p != who.0 && self.start(p) == c))
        {
            for w in self.any(39) {
                let landed = self.cell(who) == Some(self.start(w.0));
                let mut homebodies = self.homebodies(w.0);
                homebodies.retain(|&p| !self.under(Kind::NoExit, p));
                if w.0 != who.0 && landed && self.is_lone(who) {
                    if let Some(p) =
                        self.pick(w, 39, "who comes out and captures it?", &homebodies, true)?
                    {
                        self.fire(w, 39);
                        self.strike(w, 39, who)?;
                        self.come_out(p, false)?;
                    }
                }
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
            if w.0 == who.0
                || ahead.is_none_or(|d| d > 6)
                || teams & bit != 0
                || !self.hit(w, 640, who)?
            {
                continue;
            }
            self.set(w, 640, teams | bit);
            self.fire(w, 640);
            self.dueled = true;
            if self.die()? > self.die()? {
                self.lose_key(who, Some(w), 0)?;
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
        for w in self.on(790) {
            if w.0 != who.0
                && self.near(w, who, 6)
                && self.points(w) >= 4
                && self.may(w, 790, "pay 4 points to keep it out this turn?")?
                && self.hit(w, 790, who)?
            {
                self.fire(w, 790);
                self.pay(w, 4);
                self.affect(Kind::Shut, (who.0, TEAM), w, 790, End::Now);
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// A pawn has gone into its hallway: the gate closes behind it.
    pub(super) fn entered(&mut self, who: Who, plan: &Plan) -> Res {
        let team = who.0;
        let gate = self.gate(team);
        let friends = |game: &Self, id: u16| {
            let mut pawns = game.on(id);
            pawns.retain(|&w| w.0 == team && w != who);
            pawns
        };
        let points = std::mem::take(&mut self.pawn_mut(who).points);
        if points > 0 && self.own(who, 672) {
            let allies = self.allies(who);
            if let Some(a) = self.pick(who, 672, "who gets its points?", &allies, false)? {
                self.fire(who, 672);
                self.take_or_hold(a, points)?;
            }
        }
        let carrier = self.has_key(who);
        if carrier {
            let mut kept = false;
            if self.own(who, 644) {
                let mut near = self.allies(who);
                near.retain(|&a| self.near_cell(a, gate, 6));
                self.fire(who, 644);
                if self.die()? >= 5 {
                    if let Some(a) = self.pick(who, 644, "who gets the key?", &near, false)? {
                        self.move_key(who, a)?;
                        kept = true;
                    }
                }
            }
            if !kept {
                self.pawn_mut(who).has_key = false;
                self.news.push("used the key".into());
                self.key_gone(team);
            }
            if self.own(who, 647) {
                self.fire(who, 647);
                self.lower_cost(team, 12);
            }
            for w in friends(self, 408) {
                if plan.roll > 0 {
                    self.fire(w, 408);
                    self.gain((w, 408), w, plan.roll)?;
                }
            }
            for w in friends(self, 645) {
                self.fire(w, 645);
                self.gain((w, 645), w, 3)?;
            }
            for w in self.on(651) {
                if w.0 != team && self.near_cell(w, gate, 6) {
                    self.fire(w, 651);
                    self.gain((w, 651), w, 3)?;
                }
            }
            for w in self.on(668) {
                if w.0 != team && self.near_cell(w, gate, 6) {
                    self.fire(w, 668);
                    let end = self.next_turn(team);
                    self.affect(Kind::NoBank, (team, TEAM), w, 668, end);
                }
            }
            for w in friends(self, 652) {
                for f in self.foes(team) {
                    if self.near_cell(f, gate, 2) && self.is_lone(f) {
                        self.fire(w, 652);
                        self.hop((w, 652), f, -2, false)?;
                    }
                }
            }
            for w in self.any(653) {
                let mut homebodies = self.homebodies(team);
                homebodies.retain(|&p| self.can_exit(p));
                if w.0 == team {
                    if let Some(p) = self.pick(w, 653, "who comes out?", &homebodies, false)? {
                        self.fire(w, 653);
                        self.come_out(p, false)?;
                    }
                }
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
            for w in friends(self, 636) {
                let behind = self.cell(w).map(|c| self.dist(c, gate));
                if behind.is_some_and(|d| d <= 2)
                    && self.may(w, 636, "follow it into the hallway?")?
                {
                    let to = self.board.entry_steps() + 1;
                    if self.pawns_at(team, to, Some(w)).len() < SQUARE_CAPACITY {
                        self.fire(w, 636);
                        self.put(w, Some(to), &[]);
                        self.pawn_mut(w).points = 0;
                    }
                }
            }
            for w in friends(self, 669) {
                if self.cell(w) != Some(gate)
                    && self.has_room(w, gate)
                    && self.may(w, 669, "move to your hallway entrance?")?
                {
                    self.fire(w, 669);
                    self.jump_to(w, self.board.entry_steps(), false)?;
                }
            }
        }
        if self.own(who, 662) {
            self.fire(who, 662);
            self.offer_any((who, 662), 10, true)?;
        }
        if self.own(who, 677) {
            let mut others = self.allies(who);
            others.retain(|&a| self.can_hop(a, 3));
            if let Some(a) = self.pick(who, 677, "who moves 3?", &others, true)? {
                self.fire(who, 677);
                self.hop((who, 677), a, 3, false)?;
            }
        }
        if self.own(who, 681) {
            for f in self.foes(team) {
                if self.points(f) > 0 {
                    self.fire(who, 681);
                    self.lose((who, 681), f, 1)?;
                }
            }
        }
        // Some squares more at once, but not into the goal.
        let mut leaders = self.goal(694);
        leaders.retain(|&w| w.0 == team && self.var(w, 694) == 1);
        let lead = leaders.first().map(|&w| (w, 694));
        let fast = self.own(who, 646).then_some((who, 646));
        for (w, id) in lead.into_iter().chain(fast) {
            self.set(w, 694, 0);
            let left = self.board.trip_length() - self.pawn(who).progress.unwrap_or(0);
            let numbers: Vec<u32> = (0..=3).filter(|&n| (n as usize) < left).collect();
            let n = self.pick_number(w, id, "how many squares more?", &numbers)?;
            if n > 0 && self.can_hop(who, i64::from(n)) {
                self.fire(w, id);
                self.hop((w, id), who, i64::from(n), false)?;
            }
        }
        Ok(())
    }

    /// Points for a pawn that keeps them even with a key in the team.
    pub(super) fn take_or_hold(&mut self, who: Who, n: u32) -> Res {
        if self.team_key(who.0) {
            let most = KEY_POINTS - 1;
            let pawn = self.pawn_mut(who);
            pawn.points = (pawn.points + n).min(most).max(pawn.points);
            Ok(())
        } else {
            self.deposit(who, n, None)
        }
    }

    /// A pawn has got to the goal.
    pub(super) fn arrived(&mut self, who: Who, plan: &Plan) -> Res {
        let team = who.0;
        let gate = self.gate(team);
        self.news.push("got a pawn to the goal".into());
        let savings = std::mem::take(&mut self.pawn_mut(who).points);
        let own = |game: &Self, id: u16| game.own(who, id);
        let allies = self.allies(who);
        let free = !self.team_key(team);
        if savings > 0 && own(self, 731) {
            if let Some(a) = self.pick(who, 731, "who gets its points?", &allies, false)? {
                self.fire(who, 731);
                self.take_or_hold(a, savings)?;
            }
        }
        if own(self, 711) && free {
            if let Some(a) = self.pick(who, 711, "who gets 5 points?", &allies, false)? {
                self.fire(who, 711);
                self.gain((who, 711), a, 5)?;
            }
        }
        if own(self, 212) {
            self.fire(who, 212);
            self.lower_cost(team, 12);
        }
        if own(self, 211) {
            for f in self.foes(team) {
                if self.near_cell(f, gate, 6) && self.is_lone(f) {
                    self.fire(who, 211);
                    self.hop((who, 211), f, -2, false)?;
                }
            }
        }
        if own(self, 716) {
            for f in self.foes(team) {
                if self.near_cell(f, gate, 6) && self.points(f) > 0 {
                    self.fire(who, 716);
                    self.lose((who, 716), f, 2)?;
                }
            }
        }
        if own(self, 719) {
            if let [f] = self.on_cell(gate)[..] {
                if f.0 != team {
                    self.fire(who, 719);
                    self.strike(who, 719, f)?;
                }
            }
        }
        if own(self, 734) {
            let foes = self.foes(team);
            if let Some(f) = self.pick(who, 734, "which foe moves 5 back?", &foes, true)? {
                self.fire(who, 734);
                self.hop((who, 734), f, -5, false)?;
            }
        }
        if own(self, 713) {
            self.fire(who, 713);
            self.affect(Kind::Shield, (team, TEAM), who, 713, End::Start(team));
        }
        if team == self.turn {
            if own(self, 714) {
                self.fire(who, 714);
                self.extra.push(false);
            }
            if own(self, 717) {
                self.memory.clear_pass = true;
            }
        }
        if own(self, 721) {
            self.set(who, 721, 1);
        }
        if own(self, 673) {
            self.set(who, 673, i64::from(self.turns[team]) + 1);
        }
        if own(self, 694) {
            self.set(who, 694, 1);
        }
        if own(self, 715) {
            let mut homebodies = self.homebodies(team);
            homebodies.retain(|&p| self.can_exit(p));
            if let Some(p) = self.pick(who, 715, "who comes out?", &homebodies, false)? {
                self.fire(who, 715);
                self.come_out(p, false)?;
            }
        }
        if own(self, 690) {
            let mut others: Vec<Who> = self.of(team).collect();
            let trip = self.board.trip_length();
            others.retain(|&p| {
                self.inside(p) && self.pawn(p).progress.is_some_and(|at| at + 1 < trip)
            });
            if let Some(p) = self.pick(who, 690, "who moves up to 3?", &others, true)? {
                let left = trip - self.pawn(p).progress.unwrap_or(0) - 1;
                self.fire(who, 690);
                self.hop((who, 690), p, left.min(3) as i64, false)?;
            }
        }
        if let (true, Some(c)) = (own(self, 712), self.carrier_of(team)) {
            self.offer((who, 712), c, 5)?;
        }
        if own(self, 720) {
            for a in self.allies(who) {
                self.offer((who, 720), a, 1)?;
            }
        }
        if own(self, 718) {
            self.offer_swap(who, 718)?;
        }
        if let (true, Some(c)) = (own(self, 738), self.carrier_of(team)) {
            let mut others = self.allies(who);
            others.retain(|&a| a != c);
            if let Some(a) = self.pick(who, 738, "who gets the key?", &others, true)? {
                self.fire(who, 738);
                self.move_key(c, a)?;
            }
        }
        for w in self.on(730) {
            if w.0 == team {
                self.offer((w, 730), w, 3)?;
            }
        }
        for w in self.on(740) {
            if w.0 == team {
                self.fire(w, 740);
                self.gain((w, 740), w, 3)?;
            }
        }
        if own(self, 990) {
            let others: Vec<Who> = self
                .of(team)
                .filter(|&p| p != who && !self.at_goal(p))
                .collect();
            if let Some(p) = self.pick(who, 990, "who gets a second ability?", &others, false)? {
                self.fire(who, 990);
                if let Some(id) = self.pick_unpicked(who, 990)? {
                    let mut kit = self.kits[p.0][p.1].clone();
                    kit.push(id);
                    self.set_kit(p, kit);
                }
            }
        }
        for w in self.any(977) {
            let kit = self.kits[who.0][who.1].clone();
            if w.0 == team && w != who && !kit.is_empty() {
                let text = format!("take {}?", self.kit_name(&kit));
                if self.may(w, 977, &text)? {
                    self.fire(w, 977);
                    self.set_kit(w, kit);
                }
            }
        }
        for w in self.any(987) {
            if w.0 == team && w != who {
                self.fire(w, 987);
                if let Some(id) = self.pick_unpicked(w, 987)? {
                    self.set_kit(w, vec![id]);
                }
            }
        }
        // The other teams.
        for w in self.any(237) {
            if w.0 != team {
                self.fire(w, 237);
                self.offer_any((w, 237), 5, true)?;
            }
        }
        for w in self.any(37) {
            let mut homebodies = self.homebodies(w.0);
            homebodies.retain(|&p| self.can_exit(p));
            if w.0 != team {
                if let Some(p) = self.pick(w, 37, "who comes out?", &homebodies, true)? {
                    self.fire(w, 37);
                    self.come_out(p, false)?;
                }
            }
        }
        if self.homes(team) == self.pawn_count() - 1 {
            for w in self.any(150) {
                if w.0 != team {
                    self.fire(w, 150);
                    self.extra_turns.push(w.0);
                }
            }
        }
        // The bonus.
        let mut n = GOAL_BONUS;
        if own(self, 208) {
            self.fire(who, 208);
            n = 20;
        }
        let bonus = Bonus {
            n,
            earner: who.1,
            capture: false,
            own: false,
        };
        if own(self, 220) && self.may(who, 220, "split the bonus in two?")? {
            self.fire(who, 220);
            let half = Bonus { n: n / 2, ..bonus };
            self.award(team, half, None)?;
            return self.award(team, half, None);
        }
        debug_assert!(plan.to == self.board.trip_length());
        self.award(team, bonus, None)
    }

    /// Offers to swap two pawns of a team on the track.
    pub(super) fn offer_swap(&mut self, who: Who, id: u16) -> Res<bool> {
        let mut team = self.team_on(who.0);
        team.retain(|&p| id != 210 || !self.has_key(p));
        if team.len() < 2 {
            return Ok(false);
        }
        let Some(a) = self.pick(who, id, "swap which pawn?", &team, true)? else {
            return Ok(false);
        };
        team.retain(|&p| p != a);
        let Some(b) = self.pick(who, id, "with which one?", &team, false)? else {
            return Ok(false);
        };
        self.fire(who, id);
        self.swap_places(who, id, a, b)
    }
}
