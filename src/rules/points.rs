//! Banking points, giving them, and building, giving and losing the key.

use super::*;

impl Match {
    /// The points that make a pawn the carrier.
    pub fn key_cost(&self, who: Who) -> u32 {
        let team = who.0;
        let hall = |id: u16| self.hall(id).iter().any(|w| w.0 == team);
        let any = |id: u16| self.any(id).iter().any(|w| w.0 == team);
        let smith = self
            .on(385)
            .iter()
            .any(|&w| w.0 == team && self.with(w, who));
        let altar = self
            .tokens
            .iter()
            .any(|t| t.ability == 941 && t.by.0 == team && self.cell(who) == Some(t.cell));
        let cheapest = [
            (self.has(who, 377), 12),
            (smith, 13),
            (altar, 12),
            (hall(710), 14),
            (any(392) && self.is_last(team), 13),
            (any(398) && self.homes(team) == self.pawn_count() - 1, 8),
            (any(963) && self.keys_built[team] == 0, 10),
        ]
        .into_iter()
        .filter_map(|(when, cost)| when.then_some(cost))
        .chain(self.next_cost[team])
        .min()
        .unwrap_or(KEY_POINTS);
        let stall = self.is_finishing(team) && self.any(399).iter().any(|w| w.0 != team);
        cheapest + self.surcharge[team] + if stall { 3 } else { 0 }
    }

    /// The ability that lets a pawn hold points while its team has a key.
    fn side_savings(&self, who: Who) -> Option<(Who, u16, u32)> {
        if self.has(who, 407) {
            return Some((who, 407, 20));
        }
        if self.has(who, 401) {
            return Some((who, 401, 12));
        }
        let carrier = self.carrier_of(who.0)?;
        if self.has(carrier, 415) && who != carrier {
            return Some((carrier, 415, 5));
        }
        let clerk = self.hall(703).into_iter().find(|w| w.0 == who.0)?;
        (who != carrier).then_some((clerk, 703, 10))
    }

    /// The most points a pawn can hold where it is. Before its first lap is
    /// done they cannot be enough for the key.
    fn room(&self, who: Who) -> u32 {
        let most = self.room_after_lap(who);
        if self.waits_for_lap(who) {
            most.min(self.key_cost(who) - 1)
        } else {
            most
        }
    }

    /// true for a pawn on the track that cannot build the key until it has done
    /// a full lap.
    pub fn waits_for_lap(&self, who: Who) -> bool {
        self.cell(who).is_some() && !self.has_lapped(who) && !self.has(who, 395)
    }

    fn room_after_lap(&self, who: Who) -> u32 {
        if self.own(who, 60) || self.own(who, 349) {
            return 0;
        }
        if self.at_home(who) {
            let (bank, vault) = (self.own(who, 354), self.own(who, 18));
            return if vault { 14 } else { u32::from(bank) * 10 };
        }
        if self.cell(who).is_none() {
            return if self.inside(who) && self.own(who, 731) {
                6
            } else {
                0
            };
        }
        if self.team_key(who.0) {
            return self.side_savings(who).map_or(0, |s| s.2);
        }
        if self.has(who, 395) || self.has(who, 386) {
            20
        } else if self.has(who, 353) {
            10
        } else {
            KEY_POINTS + 6
        }
    }

    /// true if a foe's ability keeps a pawn from banking.
    fn bank_blocked(&self, who: Who) -> bool {
        if self.under(Kind::NoBank, who) {
            return true;
        }
        if self.is_proof(who) {
            return false;
        }
        let foe = |id: u16, test: &dyn Fn(Who) -> bool| {
            self.on(id).iter().any(|&w| w.0 != who.0 && test(w))
        };
        let same = |w: Who| self.with(w, who) && self.on_safe(who);
        foe(295, &same)
            || foe(848, &same)
            || foe(340, &|w| self.near(w, who, 2))
            || foe(403, &|w| self.has_key(w) && self.near(w, who, 6))
            || foe(752, &|w| self.points(w) >= 10 && self.near(w, who, 3))
    }

    /// true if a roll can be banked on a pawn.
    pub(super) fn can_bank(&self, who: Who, value: u32) -> bool {
        if self.is_bound(who, Only::Any) || self.has_key(who) {
            return false;
        }
        if value > 3 && self.own(who, 343) {
            return false;
        }
        if self.has(who, 349) {
            let legal = !self.team_key(who.0) && !self.bank_blocked(who);
            let worth = self.roll_worth(who.0, value);
            return legal && self.can_hop(who, i64::from(worth) * 2);
        }
        let home = self.at_home(who) && self.own(who, 354);
        let hall = self.inside(who) && self.own(who, 731);
        let there = self.cell(who).is_some() || home || hall;
        there
            && self.points(who) < self.room(who)
            && !(self.team_key(who.0) && self.cell(who).is_none())
            && !self.bank_blocked(who)
    }

    /// Spends a roll on points for a pawn.
    pub(super) fn bank(&mut self, who: Who, value: u32) -> Res {
        let worth = self.roll_worth(who.0, value);
        self.news
            .push(format!("banked {worth} on pawn {}", self.name(who)));
        if self.has(who, 349) {
            self.fire(who, 349);
            self.hop((who, 349), who, i64::from(worth) * 2, false)?;
            return Ok(());
        }
        let own = |game: &Self, id: u16| game.own(who, id);
        let mut n = i64::from(worth);
        if own(self, 345) {
            let mut dice = self.memory.dice.clone();
            dice.push(value);
            dice.sort_unstable();
            dice.dedup();
            if dice.len() > 1 {
                let best = self.pick_number(who, 345, "bank which die?", &dice)?;
                if best != value {
                    self.fire(who, 345);
                    n = i64::from(self.roll_worth(who.0, best));
                }
            }
        }
        for (id, when, worth) in [
            (359, true, 4),
            (361, value == 1, 6),
            (343, true, n * 2),
            (96, value == AGAIN_ROLL, 9),
        ] {
            if when && own(self, id) {
                self.fire(who, id);
                n = worth;
            }
        }
        if let Some((w, id, _)) = self.side_savings(who).filter(|_| self.team_key(who.0)) {
            if id != 407 {
                self.fire(w, id);
            }
        }
        let only = self.team_on(who.0) == [who];
        for (id, when, k) in [
            (353, true, 2),
            (370, true, 3),
            (360, self.var(who, 360) == 0, 2),
            (855, only, 2),
            (409, self.var(who, 409) == 1, 2),
            (620, self.var(who, 620) == 1, 2),
            (821, self.var(who, 821) == 1, 2),
        ] {
            if when && own(self, id) {
                self.fire(who, id);
                n *= k;
                match id {
                    360 | 370 => self.set(who, id, 1),
                    409 | 620 | 821 => self.set(who, id, 0),
                    _ => {}
                }
            }
        }
        for w in self.goal(721) {
            if w.0 == who.0 && self.var(w, 721) == 1 {
                self.fire(w, 721);
                self.set(w, 721, 0);
                n *= 2;
            }
        }
        let safe = self.on_safe(who);
        let points = self.points(who);
        let foe_key = self.others(who.0).any(|p| self.team_key(p)) && !self.team_key(who.0);
        let richer = self
            .foes_near(who, 6)
            .iter()
            .any(|&f| self.points(f) > points);
        for (id, when, k) in [
            (291, safe, 1),
            (351, true, 2),
            (355, value.is_multiple_of(2), 1),
            (366, self.is_late(who.0), 2),
            (412, foe_key, 1),
            (744, points >= 5, 1),
            (807, richer, 1),
            (831, self.is_alone(who, 3), 1),
            (886, self.team_on(who.0).len() == self.pawn_count(), 1),
        ] {
            if when && self.has(who, id) {
                n += self.amp(who, k);
                self.fire(who, id);
            }
        }
        for w in self.any(369) {
            if w.0 == who.0 && self.var(w, 369) == 1 {
                self.set(w, 369, 0);
                self.fire(w, 369);
                n += 2;
            }
        }
        for w in self.hall(698) {
            if w.0 == who.0 && safe {
                self.fire(w, 698);
                n += 1;
            }
        }
        for t in self.tokens.clone() {
            if t.ability == 938 && t.by.0 == who.0 && self.cell(who) == Some(t.cell) {
                self.fire(t.by, 938);
                n += 1;
            }
        }
        if !self.is_proof(who) {
            for w in self.on(367) {
                if w.0 != who.0 && self.near(w, who, 6) {
                    self.fire(w, 367);
                    n -= 1;
                }
            }
            for w in self.on(368) {
                if w.0 != who.0 && self.is_leading(who.0) {
                    self.fire(w, 368);
                    n -= 1;
                }
            }
            for w in self.on(154) {
                if w.0 != who.0 && self.near(w, who, 6) && !self.team_key(w.0) && n > 0 {
                    self.fire(w, 154);
                    n -= 1;
                    self.gain((w, 154), w, 1)?;
                }
            }
        }
        let mut n = n.max(0) as u32;
        if own(self, 342) {
            // Up to two others take a part.
            for _ in 0..2 {
                let mut others = self.allies(who);
                others.retain(|&a| self.can_bank(a, n));
                if n < 2 || others.is_empty() {
                    break;
                }
                let Some(ally) = self.pick(who, 342, "who else gets points?", &others, true)?
                else {
                    break;
                };
                let numbers: Vec<u32> = (1..n).collect();
                let part = self.pick_number(who, 342, "how many?", &numbers)?;
                self.fire(who, 342);
                n -= part;
                self.deposit(ally, part, None)?;
            }
        }
        if own(self, 344) && self.var(who, 344) == 0 {
            self.fire(who, 344);
            self.set(who, 344, i64::from(n) + 1);
            return self.after_bank(who, value, 0);
        }
        if own(self, 371) && self.may(who, 371, "roll again to bank more? A 1 or 2 loses both")? {
            self.fire(who, 371);
            let more = self.die()?;
            n = if more <= 2 { 0 } else { n + more };
        }
        if own(self, 350) && self.may(who, 350, "roll for 3 more points or none?")? {
            self.fire(who, 350);
            n = if self.die()? >= 4 { n + 3 } else { 0 };
        }
        let before = self.points(who);
        self.deposit(who, n, Some(value))?;
        self.after_bank(who, value, before)
    }

    /// What follows a bank.
    fn after_bank(&mut self, who: Who, value: u32, before: u32) -> Res {
        let points = self.points(who);
        if self.has(who, 352) {
            let mut foes = self.foes_near(who, 0);
            foes.retain(|&f| self.points(f) > 0);
            if let Some(&f) = foes.first() {
                self.fire(who, 352);
                self.lose((who, 352), f, value)?;
            }
        }
        if self.has(who, 356) {
            if let Some(&mate) = self.mates(who).first() {
                self.fire(who, 356);
                self.gain((who, 356), mate, 1)?;
            }
        }
        for w in self.on(364) {
            if w.0 == who.0 && w != who {
                self.fire(w, 364);
                self.gain((w, 364), w, 1)?;
            }
        }
        for w in self.on(98) {
            if w.0 == who.0
                && w != who
                && value == AGAIN_ROLL
                && self.points(w) + 2 < self.key_cost(w)
            {
                self.fire(w, 98);
                self.gain((w, 98), w, 2)?;
            }
        }
        if self.has(who, 357) {
            self.offer((who, 357), who, 1)?;
        }
        if self.has(who, 358) && !self.has_key(who) {
            self.fire(who, 358);
            self.shield(who, 358);
        }
        if self.has(who, 813) && points >= 8 && before < 8 {
            self.offer((who, 813), who, 2)?;
        }
        if self.has(who, 820) && points >= 10 && before < 10 {
            self.fire(who, 820);
            self.shield(who, 820);
        }
        if self.has(who, 821) && points + 2 == self.key_cost(who) {
            self.set(who, 821, 1);
        }
        Ok(())
    }

    /// Gives points to a pawn on the track because of an ability. The normal
    /// banking rules apply.
    pub(super) fn gain(&mut self, by: (Who, u16), who: Who, n: u32) -> Res {
        if self.cell(who).is_none() || self.has_key(who) || self.team_key(who.0) {
            return Ok(());
        }
        let n = self.amp(by.0, i64::from(n)) as u32;
        self.deposit(who, n, None)
    }

    /// Adds points to a pawn, up to the most it can hold, and builds the key if
    /// they are enough and it has done a full lap. `roll` is the one that was banked, if any.
    pub(super) fn deposit(&mut self, who: Who, n: u32, roll: Option<u32>) -> Res {
        let room = self.room(who);
        let before = self.points(who);
        if n == 0 || before >= room {
            return Ok(());
        }
        let cost = self.key_cost(who);
        let mut total = before.saturating_add(n);
        if roll.is_some() && total + 1 == cost && self.has(who, 376) {
            self.fire(who, 376);
            total = cost;
        }
        if total >= cost && !self.is_proof(who) {
            for w in self.on(382) {
                if w.0 != who.0 && self.near(w, who, 2) {
                    self.fire(w, 382);
                    total = cost - 1;
                }
            }
        }
        let second = self.team_key(who.0) && !self.has(who, 407);
        let builds = self.cell(who).is_some() && !self.has(who, 395) && !second && room >= cost;
        if total >= cost && builds {
            if self.has(who, 380) {
                self.fire(who, 380);
                self.set(who, 380, 1);
                self.pawn_mut(who).points = cost;
                return Ok(());
            }
            return self.forge(who, total - cost, roll);
        }
        let most = if self.has(who, 395) {
            room
        } else {
            room.min(cost - 1)
        };
        let points = total.min(most).max(before);
        self.pawn_mut(who).points = points;
        if points == 10 && before != 10 && self.has(who, 812) && who.0 == self.turn {
            self.fire(who, 812);
            self.extra.push(false);
        }
        Ok(())
    }

    /// Makes a pawn the carrier.
    pub(super) fn forge(&mut self, who: Who, over: u32, roll: Option<u32>) -> Res {
        let team = who.0;
        if self.team_key(team) {
            self.fire(who, 407);
        }
        let pawn = self.pawn_mut(who);
        pawn.points = 0;
        pawn.has_key = true;
        self.set(who, 380, 0);
        self.set(who, 9, 0);
        self.news.push("built the key".into());
        self.keys_built[team] += 1;
        self.next_cost[team] = None;
        self.surcharge[team] = 0;
        self.spent
            .retain(|&(w, _), limit| w.0 != team || *limit != Limit::Key);
        if over > 0 {
            if self.has(who, 386) {
                self.fire(who, 386);
                self.pawn_mut(who).points = over.min(5);
            }
            if let (true, Some(&mate)) = (self.has(who, 373), self.mates(who).first()) {
                self.fire(who, 373);
                let most = self.key_cost(mate) - 1;
                let pawn = self.pawn_mut(mate);
                pawn.points = (pawn.points + over).min(most).max(pawn.points);
            }
            if self.has(who, 378) {
                self.fire(who, 378);
                self.memory.pass_reach += over;
            }
            if self.has(who, 381) {
                let mut foes = self.foes_near(who, 6);
                foes.retain(|&f| self.points(f) > 0);
                if let Some(f) = self.pick(who, 381, "which foe loses points?", &foes, false)? {
                    self.fire(who, 381);
                    self.lose((who, 381), f, over)?;
                }
            }
        }
        if self.has(who, 379) {
            self.fire(who, 379);
            self.set(who, 379, 1);
        }
        if self.has(who, 388) {
            self.fire(who, 388);
            self.affect(Kind::Through, who, who, 388, End::Now);
        }
        if self.has(who, 384) && team == self.turn {
            self.fire(who, 384);
            self.extra.push(false);
        }
        if let (true, Some(roll), Some(&mate)) = (
            self.has(who, 387),
            roll.filter(|&r| r <= 3),
            self.mates(who).first(),
        ) {
            self.fire(who, 387);
            let most = self.key_cost(mate) - 1;
            let pawn = self.pawn_mut(mate);
            pawn.points = (pawn.points + roll).min(most).max(pawn.points);
        }
        if self.has(who, 472) {
            for f in self.foes_near(who, 3) {
                if self.is_lone(f) {
                    self.fire(who, 472);
                    self.hop((who, 472), f, -1, false)?;
                }
            }
        }
        for w in self.on(389) {
            if w.0 != team && self.near(w, who, 6) && self.hit(w, 389, who)? {
                self.fire(w, 389);
                self.affect(Kind::NoGive, who, w, 389, End::Now);
                self.affect(Kind::NoPass, (team, TEAM), w, 389, End::Now);
            }
        }
        for w in self.on(394) {
            if w.0 != team {
                self.offer((w, 394), w, 3)?;
            }
        }
        for w in self.on(675) {
            if w.0 != team {
                self.fire(w, 675);
                let end = self.next_turn(team);
                self.affect(Kind::Shut, (team, TEAM), w, 675, end);
                self.affect(Kind::Shut, (team, TEAM), w, 675, End::Now);
            }
        }
        for w in self.on(396) {
            if w.0 == team {
                self.offer((w, 396), w, 3)?;
            }
        }
        if self.has(who, 393) {
            self.offer_all((who, 393), 1)?;
        }
        if self.has(who, 391) {
            let near = self.allies_near(who, 6);
            if let Some(ally) = self.pick(who, 391, "swap places with whom?", &near, true)? {
                self.fire(who, 391);
                self.swap_places(who, 391, who, ally)?;
            }
        }
        if let (true, Some(cell)) = (self.has(who, 383), self.cell(who)) {
            let safe = self.next_safe(cell, 1).filter(|&c| self.dist(cell, c) <= 6);
            if let Some(safe) = safe.filter(|&c| self.has_room(who, c)) {
                if self.may(who, 383, "move to the next safe square?")? {
                    self.fire(who, 383);
                    self.jump(who, safe, false)?;
                }
            }
        }
        if let (true, true, true) = (over > 0, self.has(who, 374), roll.is_some()) {
            self.fire(who, 374);
            self.hop((who, 374), who, i64::from(over), false)?;
        }
        if self.has(who, 375) && self.has_key(who) {
            let near = self.allies_near(who, 3);
            if let Some(ally) = self.pick(who, 375, "give the key to whom?", &near, true)? {
                self.fire(who, 375);
                if let Some(throw) = self.throw_from(who, ally, 3) {
                    self.throw_key(throw)?;
                } else {
                    self.move_key(who, ally)?;
                }
            }
        }
        for w in self.on(657) {
            if w.0 == team && w != who && self.near_cell(w, self.gate(team), 2) && self.has_key(who)
            {
                let text = "take the new key?";
                if self.may(w, 657, text)? {
                    self.fire(w, 657);
                    self.move_key(who, w)?;
                }
            }
        }
        if self.has_key(who) && self.has(who, 514) && team == self.turn {
            let value = self.logged_choice(who, 514, "pass the key at once with a new roll?")?;
            if let Some(value) = value {
                self.offer_throw(who, value, 514, None)?;
            }
        }
        self.key_at_gate(who)
    }

    /// Offers a new roll, and rolls it.
    fn logged_choice(&mut self, who: Who, id: u16, text: &str) -> Res<Option<u32>> {
        if !self.may(who, id, text)? {
            return Ok(None);
        }
        self.fire(who, id);
        self.die().map(Some)
    }

    /// A pawn that gets the key at its gate can go in at once.
    fn key_at_gate(&mut self, who: Who) -> Res {
        let at_gate = self.pawn(who).progress == Some(self.board.entry_steps());
        let ready = at_gate && self.has_lapped(who) && self.has_key(who);
        if ready && self.has(who, 638) && self.can_hop(who, 1) {
            self.fire(who, 638);
            self.hop((who, 638), who, 1, false)?;
        }
        Ok(())
    }

    /// Changes the carrier, without anything else.
    pub(super) fn move_key(&mut self, from: Who, to: Who) -> Res {
        self.pawn_mut(from).has_key = false;
        self.set(from, 379, 0);
        self.take_key(to)
    }

    /// Gives a pawn a key that nobody has.
    pub(super) fn take_key(&mut self, who: Who) -> Res {
        self.pawn_mut(who).has_key = true;
        self.set(who, 9, 0);
        self.set(who, 380, 0);
        self.key_at_gate(who)
    }

    // Giving.

    /// Why a pawn can give points, or the key, to another one: the ability that
    /// makes it possible, 0 on the same square, or `None`.
    fn gift_by(&self, from: Who, to: Who, key: bool) -> Option<(Who, u16)> {
        let beside = self.next_to(from, to);
        if self.under(Kind::NoGive, from) {
            return None;
        }
        if !self.is_proof(from) {
            let foe = |id: u16, reach: usize| {
                self.on(id)
                    .iter()
                    .any(|&w| w.0 != from.0 && self.near(w, from, reach))
            };
            let foe_key = self
                .on(411)
                .iter()
                .any(|&w| w.0 != from.0 && self.team_key(from.0) && self.near(w, from, 3));
            let cell = foe(848, 0) && self.on_safe(from);
            let blocked = if key {
                self.on(440)
                    .iter()
                    .any(|&w| w.0 != from.0 && self.next_to(w, from))
            } else {
                foe_key || cell || (self.is_loaded(from) && foe(804, 3))
            };
            if blocked {
                return None;
            }
        }
        if self.with(from, to) {
            return Some((from, 0));
        }
        let hall = |id: u16| self.hall(id).into_iter().find(|w| w.0 == from.0);
        let either = |id: u16| [from, to].into_iter().find(|&w| self.has(w, id));
        if beside {
            if let Some(w) = either(839) {
                return Some((w, 839));
            }
            let ids = if key { (433, 707) } else { (422, 704) };
            if let Some(w) = either(ids.0) {
                return Some((w, ids.0));
            }
            if let Some(w) = hall(ids.1) {
                return Some((w, ids.1));
            }
            if key && self.has(to, 761) && !self.is_loaded(to) {
                return Some((to, 761));
            }
        }
        if self.on_safe(from) {
            if self.has(from, 294) && self.on_safe(to) && self.near(from, to, 6) {
                return Some((from, 294));
            }
            if self.has(from, 306) && self.near(from, to, 3) {
                return Some((from, 306));
            }
        }
        if key {
            let at_gate = self.cell(to) == Some(self.gate(to.0));
            return (at_gate && self.has(to, 643) && self.near(from, to, 6)).then_some((to, 643));
        }
        if self.at_home(to) && self.own(to, 18) && self.cell(from).is_some() {
            return Some((to, 18));
        }
        if self.cell(from).is_none() || self.cell(to).is_none() {
            return None;
        }
        for (a, b) in [(from, to), (to, from)] {
            if self.has(a, 430) && self.var(a, 430) == self.code(b) {
                return Some((a, 430));
            }
        }
        if self.under(Kind::Rally, to) {
            return Some((to, 498));
        }
        self.on(428)
            .into_iter()
            .find(|&w| {
                w.0 == from.0
                    && self.next_to(w, from)
                    && self.next_to(w, to)
                    && !self.with(from, to)
            })
            .map(|w| (w, 428))
    }

    /// Every [`Action::Give`] possible now.
    pub fn gifts(&self) -> Vec<Action> {
        if matches!(self.stage, Stage::Over | Stage::Draft) {
            return Vec::new();
        }
        self.gifts_of(self.turn)
            .into_iter()
            .map(|(from, to)| Action::Give {
                from: from.1,
                to: to.1,
            })
            .collect()
    }

    pub(super) fn gifts_of(&self, player: usize) -> Vec<(Who, Who)> {
        let mut gifts = Vec::new();
        for from in self.of(player) {
            for to in self.of(player) {
                if from != to && self.is_loaded(from) && self.can_give(from, to) {
                    gifts.push((from, to));
                }
            }
        }
        gifts
    }

    fn can_give(&self, from: Who, to: Who) -> bool {
        if self.has_key(from) {
            let takes = !self.own(to, 60) && !self.own(to, 395) && !self.has_key(to);
            return takes && !self.own(from, 377) && self.gift_by(from, to, true).is_some();
        }
        self.can_donate(from, to) && self.gift_by(from, to, false).is_some()
    }

    /// true if a pawn could take the points of another one.
    pub(super) fn can_donate(&self, from: Who, to: Who) -> bool {
        // Points cannot make a second key, nor add to the one there is.
        let sum = self.points(from) + self.points(to);
        let second_key = self.team_key(from.0) && sum >= KEY_POINTS;
        self.points(from) > 0
            && !self.has_key(to)
            && !second_key
            && !self.own(to, 60)
            && !self.own(to, 349)
            && self.points(to) < KEY_POINTS
            // They would be lost.
            && !(self.waits_for_lap(to) && self.points(to) + 1 >= self.key_cost(to))
            && !(self.at_home(to) && self.points(to) >= 14)
    }

    /// Gives the key, or else the points.
    pub(super) fn give(&mut self, from: Who, to: Who) -> Res {
        let key = self.has_key(from);
        if let Some((w, id)) = self.gift_by(from, to, key) {
            self.fire(w, id);
        }
        if key {
            self.hand_over(from, to)
        } else {
            let mut n = None;
            if self.has(from, 418) && self.points(from) > 1 {
                let numbers: Vec<u32> = (1..=self.points(from)).rev().collect();
                n = Some(self.pick_number(from, 418, "give how many points?", &numbers)?);
                self.fire(from, 418);
            }
            self.donate(from, to, n)
        }
    }

    /// Offers two pawns to give each other their points.
    pub(super) fn swap_points(&mut self, by: Who, id: u16, a: Who, b: Who) -> Res {
        let mut ways = vec![(a, b), (b, a)];
        ways.retain(|&(from, to)| self.can_donate(from, to));
        if ways.is_empty() {
            return Ok(());
        }
        let mut labels: Vec<String> = ways
            .iter()
            .map(|&(from, to)| {
                format!(
                    "{} → {}: {} points",
                    self.name(from),
                    self.name(to),
                    self.points(from)
                )
            })
            .collect();
        labels.push("No".into());
        let i = self.pick_label(by, id, "give points?", &labels)?;
        if let Some(&(from, to)) = ways.get(i) {
            self.fire(by, id);
            self.donate(from, to, None)?;
        }
        Ok(())
    }

    /// Moves the points of a pawn, or some of them, to another one.
    pub(super) fn donate(&mut self, from: Who, to: Who, some: Option<u32>) -> Res {
        let points = self.points(from);
        let given = some.unwrap_or(points).min(points);
        if given == 0 {
            return Ok(());
        }
        self.pay(from, given);
        self.news.push(format!(
            "gave {given} points from pawn {} to pawn {}",
            self.name(from),
            self.name(to)
        ));
        let mut n = given;
        if !self.is_proof(from) {
            for w in self.on(425) {
                if w.0 != from.0 && self.near(w, from, 3) && !self.team_key(w.0) && n > 0 {
                    self.fire(w, 425);
                    n -= 1;
                    self.gain((w, 425), w, 1)?;
                }
            }
        }
        if self.has(from, 429) && self.points(to) < 14 {
            self.fire(from, 429);
            n = (n * 2).min(14_u32.saturating_sub(self.points(to))).max(n);
        }
        if self.has(from, 453) {
            self.fire(from, 453);
            if self.die()? == 6 {
                n += 3;
            }
        }
        for (w, id, when, k) in [
            (from, 444, true, 2),
            (to, 419, true, 1),
            (to, 758, !self.is_loaded(to), 2),
        ] {
            if when && self.has(w, id) {
                self.fire(w, id);
                n += k;
            }
        }
        if self.has(to, 420) && self.cell(from).is_some() {
            self.fire(to, 420);
            self.pawn_mut(from).points += given.min(2);
        }
        let over = (self.points(to) + n).saturating_sub(KEY_POINTS);
        if over > 0 && self.has(from, 426) {
            self.fire(from, 426);
            self.pawn_mut(from).points += over.min(given);
            n -= over;
        }
        let had_key = self.has_key(to);
        if self.team_key(to.0) || self.cell(to).is_none() {
            // It can hold them, though it could not bank them.
            let most = if self.at_home(to) { 14 } else { KEY_POINTS - 1 };
            let pawn = self.pawn_mut(to);
            pawn.points = (pawn.points + n).min(most).max(pawn.points);
        } else {
            self.deposit(to, n, None)?;
        }
        if self.has_key(to) && !had_key && self.has(from, 432) && from.0 == self.turn {
            self.fire(from, 432);
            self.extra.push(false);
        }
        if self.has(from, 427) && self.cell(to).is_some() {
            self.fire(from, 427);
            self.shield(to, 427);
        }
        if self.has(to, 446) && !self.has_key(to) {
            self.fire(to, 446);
            self.shield(to, 446);
        }
        if self.has(from, 449) && given >= 5 && from.0 == self.turn {
            self.fire(from, 449);
            self.extra.push(false);
        }
        if self.has(to, 447) {
            self.offer((to, 447), from, 2)?;
        }
        if self.has(from, 424) {
            if self.can_hop(from, 2) && self.offer((from, 424), from, 2)? {
            } else {
                self.offer((from, 424), from, 1)?;
            }
        }
        if self.has(from, 816) && self.points(from) == 0 && given >= 2 {
            self.offer((from, 816), from, i64::from(given / 2))?;
        }
        if self.has(to, 452) && self.points(to) > 0 {
            let mut near = self.allies(to);
            near.retain(|&a| self.next_to(a, to) && self.can_donate(to, a));
            if let Some(a) = self.pick(to, 452, "pass the points on to whom?", &near, true)? {
                self.fire(to, 452);
                self.donate(to, a, Some(n))?;
            }
        }
        Ok(())
    }

    /// Gives the key to an ally by hand.
    pub(super) fn hand_over(&mut self, from: Who, to: Who) -> Res {
        self.news.push(format!(
            "gave the key from pawn {} to pawn {}",
            self.name(from),
            self.name(to)
        ));
        self.move_key(from, to)?;
        if self.has(from, 436) {
            self.fire(from, 436);
            self.pawn_mut(from).points = (self.points(from) + 5).min(KEY_POINTS - 1);
        }
        if self.has(from, 437) {
            self.fire(from, 437);
            self.shield(to, 437);
        }
        if self.has(from, 439) && self.with(from, to) {
            self.fire(from, 439);
            self.affect(Kind::Wall, from, from, 439, End::Start(from.0));
        }
        if self.has(from, 442) && from.0 == self.turn {
            self.fire(from, 442);
            self.extra.push(false);
        }
        if self.has(to, 443) {
            for f in self.foes_near(to, 1) {
                if self.is_lone(f) {
                    self.fire(to, 443);
                    let ahead = self.ahead(to, f) == Some(1);
                    self.hop((to, 443), f, if ahead { 1 } else { -1 }, false)?;
                }
            }
        }
        if self.has(to, 435) {
            self.offer((to, 435), to, 2)?;
        }
        if self.has(from, 448) {
            self.offer((from, 448), from, 3)?;
        }
        Ok(())
    }

    // Losing the key.

    /// Destroys the key of a pawn, unless an ability saves it. `by` is the foe
    /// that does it, with this roll.
    pub(super) fn lose_key(&mut self, who: Who, by: Option<Who>, roll: u32) -> Res {
        let team = who.0;
        for w in self.on(503) {
            if w.0 == team && w != who {
                self.fire(w, 503);
                return self.move_key(who, w);
            }
        }
        if self.has(who, 505) && !self.allies(who).is_empty() {
            self.fire(who, 505);
            if self.die()? == 6 {
                let allies = self.allies(who);
                if let Some(a) = self.pick(who, 505, "who gets the key?", &allies, false)? {
                    return self.move_key(who, a);
                }
            }
        }
        for w in self.on(509) {
            let mut rich = self.team_on(team);
            rich.retain(|&p| self.points(p) >= 5);
            let allies = self.allies(who);
            if w.0 != team || rich.is_empty() || allies.is_empty() {
                continue;
            }
            if let Some(p) = self.pick(w, 509, "who pays 5 points to save the key?", &rich, true)? {
                self.fire(w, 509);
                self.pay(p, 5);
                if let Some(a) = self.pick(w, 509, "who gets the key?", &allies, false)? {
                    return self.move_key(who, a);
                }
            }
        }
        self.pawn_mut(who).has_key = false;
        self.set(who, 379, 0);
        self.key_gone(team);
        let Some(cell) = self.cell(who) else {
            return Ok(());
        };
        let mates = |game: &Self, id: u16| {
            let mut pawns = game.on(id);
            pawns.retain(|w| w.0 == team);
            pawns
        };
        if self.own(who, 504) {
            self.fire(who, 504);
            for f in self.foes_near(who, 3) {
                if self.is_lone(f) && Some(f) != by {
                    self.hop((who, 504), f, -3, false)?;
                }
            }
        }
        for w in mates(self, 483) {
            if w != who {
                self.fire(w, 483);
                self.gain((w, 483), w, 5)?;
            }
        }
        for w in self.on(484) {
            if w.0 != team && self.near_cell(w, cell, 6) {
                self.fire(w, 484);
                self.gain((w, 484), w, 3)?;
            }
        }
        for w in mates(self, 499) {
            if w != who && roll > 0 {
                self.fire(w, 499);
                self.gain((w, 499), w, roll)?;
            }
        }
        for w in mates(self, 486) {
            self.fire(w, 486);
            self.shield(w, 486);
        }
        for w in mates(self, 493) {
            self.fire(w, 493);
            self.mark(w, 493, cell, 5, None);
        }
        for w in mates(self, 494) {
            self.fire(w, 494);
            self.lower_cost(team, 12);
        }
        for w in mates(self, 498) {
            self.fire(w, 498);
            let end = self.next_turn(team);
            self.affect(Kind::Rally, w, w, 498, end);
            self.affect(Kind::Rally, w, w, 498, End::Now);
        }
        for w in self.any(508) {
            if w.0 == team && self.is_last(team) {
                self.fire(w, 508);
                self.set(w, 508, 1);
            }
        }
        if team == self.turn {
            for w in mates(self, 487) {
                self.fire(w, 487);
                self.extra.push(false);
            }
        }
        for w in mates(self, 489) {
            for f in self.foes(team) {
                if self.near_cell(f, cell, 3) && self.points(f) > 0 {
                    self.fire(w, 489);
                    self.lose((w, 489), f, 2)?;
                }
            }
        }
        if let Some(foe) = by.filter(|b| b.0 != team) {
            for w in mates(self, 488) {
                self.fire(w, 488);
                let end = self.next_turn(foe.0);
                self.affect(Kind::NoBank, (foe.0, TEAM), w, 488, end);
            }
            for w in mates(self, 500) {
                if self.points(foe) > 0 {
                    self.fire(w, 500);
                    let taken = self.lose((w, 500), foe, 3)?;
                    self.gain((w, 500), w, taken)?;
                }
            }
            for w in mates(self, 501) {
                self.fire(w, 501);
                self.affect(Kind::Marked, foe, w, 501, End::Start(team));
            }
        }
        for w in mates(self, 485) {
            for a in self.allies(w) {
                if a != who {
                    let steps = self.toward(a, w);
                    if steps != 0 {
                        self.offer((w, 485), a, steps)?;
                    }
                }
            }
        }
        for w in self.any(495) {
            let mut homebodies = self.homebodies(team);
            homebodies.retain(|&p| self.can_exit(p));
            if w.0 == team {
                if let Some(p) = self.pick(w, 495, "who comes out?", &homebodies, false)? {
                    self.fire(w, 495);
                    self.come_out(p, false)?;
                }
            }
        }
        for w in self.on(496) {
            if w.0 == team {
                self.fire(w, 496);
                self.offer_any((w, 496), 10, true)?;
            }
        }
        Ok(())
    }

    /// One step from a pawn towards another one, forward or back.
    pub(super) fn toward(&self, from: Who, to: Who) -> i64 {
        match (self.ahead(from, to), self.ahead(to, from)) {
            (Some(0), _) | (None, _) | (_, None) => 0,
            (Some(ahead), Some(back)) => {
                if ahead <= back {
                    1
                } else {
                    -1
                }
            }
        }
    }

    /// What starts again once a team's key is spent or destroyed.
    pub(super) fn key_gone(&mut self, team: usize) {
        self.spent
            .retain(|&(w, _), limit| w.0 != team || *limit != Limit::KeySpent);
        if team == self.turn {
            for w in self.on(409) {
                if w.0 == team {
                    self.set(w, 409, 1);
                }
            }
        }
    }

    /// Makes a team's next key cheaper.
    pub(super) fn lower_cost(&mut self, team: usize, cost: u32) {
        let now = self.next_cost[team].unwrap_or(KEY_POINTS);
        self.next_cost[team] = Some(now.min(cost));
    }
}
