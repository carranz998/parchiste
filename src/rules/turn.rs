//! Rolls, coming out, and the start and the end of a turn.

use super::*;

impl Match {
    // Rolls.

    /// Applies a roll of the player whose turn it is.
    pub(super) fn rolled(&mut self, value: u32) -> Res {
        let team = self.turn;
        let mut value = value;
        self.memory.rolls += 1;
        let friends = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == team);
            pawns
        };
        for w in friends(self, 148) {
            if self.var(w, 148) >= 3 && self.cell(w).is_some() {
                self.fire(w, 148);
                self.set(w, 148, 0);
                value = AGAIN_ROLL;
            }
        }
        for w in self.on(163) {
            if w.0 != team {
                let sides: Vec<u32> = (0..=6).collect();
                if self.pick_number(w, 163, "guess this roll (0 for no)", &sides)? == value {
                    self.offer((w, 163), w, 6)?;
                }
            }
        }
        value = self.foes_meddle(value)?;
        self.roll = Some(value);
        if value == AGAIN_ROLL && !self.quiet {
            self.sixth()?;
        }
        if value == 1 && !self.quiet {
            let lucky = friends(self, 87).into_iter().find(|&w| self.on_safe(w));
            if let Some(w) = lucky {
                self.fire(w, 87);
                self.again += 1;
                self.encore = self.again < AGAIN_LIMIT;
            }
        }
        // A roll kept from before.
        if let Some((n, bind)) = self.held.take() {
            self.bind = Some(bind);
            self.stage = Stage::Roll;
            self.wait_to_spend(value.saturating_add(n), false);
            return Ok(());
        }
        if self.try_exit(value)? {
            return self.after_action();
        }
        self.wait_to_spend(value, false);
        for w in self.on(166) {
            let mut pawns = self.team_on(team);
            pawns.retain(|p| !self.plans(*p, value, false).is_empty());
            if w.0 != team && pawns.len() > 1 {
                if let Some(p) =
                    self.pick(w, 166, "which pawn has to use this roll?", &pawns, true)?
                {
                    self.fire(w, 166);
                    self.bind = Some(Bind {
                        pawn: Some(p.1),
                        what: Only::Any,
                    });
                    self.reselect();
                }
            }
        }
        Ok(())
    }

    /// Foes that change a roll.
    fn foes_meddle(&mut self, mut value: u32) -> Res<u32> {
        let team = self.turn;
        let foes = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 != team);
            pawns
        };
        for w in foes(self, 147) {
            if value == AGAIN_ROLL && self.var(w, 147) == team as i64 + 1 {
                self.set(w, 147, 0);
                self.news.push("lost a 6 to a hex".into());
                value = 1;
            }
        }
        for w in self.on(161) {
            if w.0 != team {
                let numbers = [value, value.saturating_sub(1).max(1), value + 1];
                let new = self.pick_number(w, 161, "change this roll?", &numbers)?;
                if new != value {
                    self.fire(w, 161);
                    value = new;
                }
            }
        }
        for w in self.on(781) {
            if w.0 != team
                && self.points(w) >= 3
                && self.may(w, 781, &format!("pay 3 points to reroll their {value}?"))?
            {
                self.fire(w, 781);
                self.pay(w, 3);
                value = self.die()?;
            }
        }
        Ok(value)
    }

    /// A 6 gives another roll.
    pub(super) fn sixth(&mut self) -> Res {
        let team = self.turn;
        self.again += 1;
        self.memory.six = true;
        self.encore = self.again < AGAIN_LIMIT;
        for w in self.on(117) {
            if w.0 == team {
                self.fire(w, 117);
                self.gain(w, 1)?;
            }
        }
        Ok(())
    }

    /// Sends the last pawn used home, unless it is already at the goal.
    pub(super) fn punish(&mut self) -> Res {
        let team = self.turn;
        for w in self.on(112) {
            if w.0 == team {
                self.fire(w, 112);
                return Ok(());
            }
        }
        let Some(who) = self.last_used.map(|p| (team, p)) else {
            return Ok(());
        };
        if self.at_goal(who) || self.at_home(who) {
            return Ok(());
        }
        self.news.push(format!(
            "rolled a third {AGAIN_ROLL}, which sent pawn {} home",
            self.name(who)
        ));
        if self.has_key(who) {
            self.lose_key(who)?;
        }
        self.send_home(who);
        Ok(())
    }

    // Coming out.

    /// The squares where a pawn at home can come out: its start, or others that
    /// abilities add.
    fn exits(&self, who: Who) -> Vec<(usize, u16, Who)> {
        let team = who.0;
        let mut exits = Vec::new();
        let start = self.start(team);
        exits.push((start, 0, who));
        if self.own(who, 3) {
            for n in 1..=20 {
                let cell = self.shift(start, n);
                if self.barrier_on(cell).is_some() {
                    break;
                }
                if self.is_safe(cell) {
                    exits.push((cell, 3, who));
                }
            }
        }
        for w in self.on(863) {
            if let (true, Some(cell)) = (w.0 == team && self.on_safe(w), self.cell(w)) {
                exits.push((cell, 863, w));
            }
        }
        for w in self.on(883) {
            if let (true, Some(cell)) = (w.0 == team, self.cell(w)) {
                if self.dist(start, cell) <= 12 && cell != start {
                    exits.push((cell, 883, w));
                }
            }
        }
        for w in self.hall(709) {
            if let (true, Some(cell)) = (w.0 == team, self.next_safe(start, 1)) {
                exits.push((cell, 709, w));
            }
        }
        exits.retain(|&(cell, _, _)| self.exit_plan(who, cell, cell == start).is_some());
        exits
    }

    /// Coming out onto a square, as a move, if there is room for it.
    fn exit_plan(&self, who: Who, cell: usize, capture: bool) -> Option<moves::Plan> {
        let to = self.progress_after_exit(who, cell);
        let plan = moves::Plan {
            who,
            from: 0,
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
        let there = self.pawns_at(who.0, to, None).len();
        (there - self.victims(&plan).len() < SQUARE_CAPACITY).then_some(plan)
    }

    pub(super) fn can_exit(&self, who: Who) -> bool {
        self.at_home(who) && !self.exits(who).is_empty()
    }

    /// The ability that lets a pawn come out on a roll that is not a 5.
    pub(super) fn exit_by(&self, who: Who, value: u32) -> Option<(Who, u16)> {
        if !self.can_exit(who) {
            return None;
        }
        if self.under(Kind::AnyExit, who) {
            return self.effect(Kind::AnyExit, who).map(|e| (e.by, e.ability));
        }
        ((4..=6).contains(&value) && self.own(who, 31)).then_some((who, 31))
    }

    /// true if a 5 leaves the choice of not bringing a pawn out.
    pub(super) fn is_five_free(&self) -> bool {
        self.on(26).iter().any(|w| w.0 == self.turn)
    }

    /// Brings a pawn out with a roll that forces it. true if it did.
    fn try_exit(&mut self, value: u32) -> Res<bool> {
        if value != SPAWN_ROLL {
            for w in self.den(38) {
                if w.0 == self.turn
                    && self.can_exit(w)
                    && self.may(w, 38, "roll once more to bring it out?")?
                {
                    self.fire(w, 38);
                    if self.die()? >= 5 {
                        self.come_out(w, false)?;
                    }
                }
            }
            return Ok(false);
        }
        let team = self.turn;
        for w in self.den(2) {
            if w.0 == team {
                self.fire(w, 2);
                self.again += 1;
                self.encore = self.again < AGAIN_LIMIT;
            }
        }
        if self.is_five_free() {
            return Ok(false);
        }
        let mut pawns = self.homebodies(team);
        pawns.retain(|&p| self.can_exit(p) && !self.own(p, 2));
        // Without abilities they are all the same.
        let same = pawns
            .iter()
            .all(|p| self.kit(*p).is_empty() && self.points(*p) == 0);
        let who = if same {
            pawns.first().copied()
        } else {
            self.pick((team, 0), 0, "who comes out?", &pawns, false)?
        };
        let Some(who) = who else { return Ok(false) };
        self.selected = None;
        self.come_out(who, true)?;
        Ok(true)
    }

    /// Brings a pawn out. `five` if it was forced by a 5.
    pub(super) fn come_out(&mut self, who: Who, five: bool) -> Res {
        let team = who.0;
        let exits = self.exits(who);
        let start = self.start(team);
        let mut cells: Vec<usize> = exits.iter().map(|e| e.0).collect();
        cells.dedup();
        let Some(cell) = self.pick_cell(
            who,
            exits.last().map_or(0, |e| e.1),
            "where does it come out?",
            &cells,
        )?
        else {
            return Ok(());
        };
        let (_, id, by) = exits
            .into_iter()
            .find(|e| e.0 == cell)
            .unwrap_or((cell, 0, who));
        let Some(plan) = self.exit_plan(who, cell, cell == start) else {
            return Ok(());
        };
        self.news.push("brought a pawn out".into());
        self.fire(by, id);
        self.effects
            .retain(|e| e.who != who || e.kind != Kind::AnyExit);
        if team == self.turn {
            self.last_used = Some(who.1);
            self.memory.used.insert(who.1);
        }
        let victims = self.victims(&plan);
        let points = self.points(who);
        self.put(who, Some(plan.to), &[]);
        self.pawn_mut(who).points = 0;
        if points > 0 {
            self.deposit(who, points)?;
        }
        for victim in victims {
            self.capture(&plan, victim)?;
        }
        self.after_exit(who, five)?;
        if self.cell(who).is_some() {
            self.landed(who, None)?;
        }
        Ok(())
    }

    /// What abilities do when a pawn comes out.
    pub(super) fn after_exit(&mut self, who: Who, five: bool) -> Res {
        let team = who.0;
        let start = self.start(team);
        let has = |game: &Self, id: u16| game.has(who, id);
        let friends = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == team);
            pawns
        };
        // Its ability is chosen now.
        if has(self, 971) {
            self.fire(who, 971);
            if let Some(id) = self.pick_unpicked(who, 971)? {
                self.set_kit(who, vec![id]);
            }
        }
        if has(self, 7) && !self.team_key(team) {
            self.fire(who, 7);
            self.gain(who, 10)?;
        }
        if has(self, 5) {
            let mut foes = self.foes(team);
            foes.retain(|&f| {
                let ahead = self.cell(f).map(|c| self.dist(start, c));
                self.is_lone(f)
                    && ahead.is_some_and(|d| d > 0 && d <= 6)
                    && !self.under(Kind::Shield, f)
            });
            if let Some(f) = self.pick(who, 5, "jump onto which foe?", &foes, true)? {
                self.fire(who, 5);
                let cell = self.cell(f);
                if let (Some(cell), true) = (cell, self.strike(f)?) {
                    self.jump(who, cell, false)?;
                    let bonus = Bonus {
                        n: CAPTURE_BONUS,
                        earner: who.1,
                        capture: true,
                        own: false,
                    };
                    self.award(team, bonus)?;
                }
            }
        }
        if has(self, 8) {
            let mut others = self.allies(who);
            others.extend(self.foes(team));
            if let Some(p) = self.pick(who, 8, "swap places with whom?", &others, true)? {
                self.fire(who, 8);
                self.swap_places(who, p);
            }
        }
        for w in friends(self, 11) {
            if self.cell(w).is_some() {
                self.offer((w, 11), w, 10)?;
            }
        }
        for w in self.goal(727) {
            if w.0 == team {
                self.offer((w, 727), who, 2)?;
            }
        }
        if five && has(self, 4) {
            for p in self.homebodies(team) {
                if self.can_exit(p) {
                    self.fire(who, 4);
                    self.come_out(p, false)?;
                    let turn = self.turns[team];
                    self.affect(Kind::NoMove, p, who, 4, End::Turn(team, turn));
                }
            }
        }
        Ok(())
    }

    // Turns.

    /// Gives the turn to the next player.
    pub(super) fn next_player(&mut self) -> Res {
        let old = self.turn;
        // Foes that watched the turn.
        for w in self.on(890) {
            if w.0 != old && self.var(w, 890) == 1 {
                self.set(w, 890, 0);
                self.offer((w, 890), w, 1)?;
            }
        }
        let turn = self.turns[old];
        self.expire(|e| e == End::Now || matches!(e, End::Turn(p, n) if p == old && n <= turn));
        self.return_loans();
        self.turn = (old + 1) % self.pawns.len();
        self.begin()
    }

    fn expire(&mut self, over: impl Fn(End) -> bool) {
        self.effects.retain(|e| !over(e.end));
    }

    /// Starts the turn of a player.
    pub(super) fn begin(&mut self) -> Res {
        let team = self.turn;
        self.stage = Stage::Roll;
        self.selected = None;
        self.confirming = false;
        self.again = 0;
        self.encore = false;
        self.extra.clear();
        self.quiet = false;
        self.last_used = None;
        self.bind = None;
        self.held = None;
        self.rests.clear();
        self.barred.clear();
        self.memory = TurnMemory::default();
        self.turns[team] += 1;
        self.expire(|e| e == End::Start(team));
        self.tokens.retain(|t| t.until != Some(team));
        self.spent
            .retain(|&(w, _), limit| w.0 != team || *limit != Limit::Turn);
        self.memory.start = self.pawns[team].iter().map(|p| p.progress).collect();
        if self.known == [0; 16] {
            return Ok(());
        }
        self.start_effects(team)
    }

    /// What abilities do when the turn of their team starts.
    fn start_effects(&mut self, team: usize) -> Res {
        let friends = |game: &Self, id: u16| {
            let mut pawns = game.on(id);
            pawns.retain(|w| w.0 == team);
            pawns
        };
        for w in self.any(149) {
            if w.0 == team && self.team_on(team).is_empty() {
                self.fire(w, 149);
                self.extra.push(false);
            }
        }
        for w in self.goal(726) {
            let mut rich = self.team_on(team);
            rich.retain(|&p| self.points(p) > 0);
            if w.0 == team && !self.team_key(team) {
                if let Some(p) = self.pick(w, 726, "who gets 1 point?", &rich, false)? {
                    self.fire(w, 726);
                    self.gain(p, 1)?;
                }
            }
        }
        if !self.team_key(team) {
            for w in friends(self, 818) {
                if (5..=9).contains(&self.points(w)) {
                    self.fire(w, 818);
                    self.gain(w, 1)?;
                }
            }
            for w in friends(self, 867) {
                if self.on_safe(w) {
                    self.fire(w, 867);
                    self.gain(w, 1)?;
                }
            }
        }
        for w in friends(self, 423) {
            let mut near = self.allies_near(w, 3);
            near.retain(|&a| self.can_donate(w, a));
            if let Some(a) = self.pick(w, 423, "who gets up to 2 points?", &near, true)? {
                let numbers: Vec<u32> = (1..=self.points(w).min(2)).rev().collect();
                let n = self.pick_number(w, 423, "how many?", &numbers)?;
                self.fire(w, 423);
                self.donate(w, a, Some(n))?;
            }
        }
        for (id, reach) in [(314, 6), (889, 1)] {
            for w in friends(self, id) {
                let barrier = self
                    .foes_near(w, reach)
                    .into_iter()
                    .filter(|&f| id == 314 || self.ahead(w, f) == Some(1))
                    .find(|&f| self.in_barrier(f));
                if let Some(f) = barrier {
                    self.fire(w, id);
                    self.break_barrier(w, id, f)?;
                }
            }
        }
        for w in friends(self, 180) {
            let mut foes = self.foes(team);
            foes.retain(|&f| self.is_lone(f));
            if let Some(f) = self.pick(w, 180, "mark which foe?", &foes, true)? {
                self.affect(Kind::Prey, f, w, 180, End::Start(team));
            }
        }
        for w in friends(self, 55) {
            let n = self.var(w, 55);
            if n > 0 {
                self.set(w, 55, 0);
                self.hop((w, 55), w, n, true)?;
            }
        }
        for w in friends(self, 865) {
            let near: Vec<Who> = self
                .allies_near(w, 1)
                .into_iter()
                .filter(|&a| self.next_to(a, w))
                .collect();
            if let Some(a) = self.pick(w, 865, "swap places with whom?", &near, true)? {
                self.fire(w, 865);
                self.swap_places(w, a);
            }
        }
        for w in friends(self, 866) {
            let mut near = self.allies_near(w, 1);
            near.retain(|&a| self.next_to(a, w) && !self.has_key(a));
            if let Some(a) = self.pick(w, 866, "protect whom?", &near, false)? {
                self.fire(w, 866);
                self.shield(a, 866);
            }
        }
        for w in friends(self, 909) {
            let mut carriers = self.foes_near(w, 6);
            carriers.retain(|&f| self.has_key(f));
            if let Some(&f) = carriers.first() {
                let step = self.toward(w, f);
                if step != 0 {
                    self.offer((w, 909), w, step)?;
                }
            }
        }
        for w in friends(self, 462) {
            if self.has_key(w) {
                for a in self.allies_near(w, 6) {
                    let step = self.toward(a, w);
                    if step != 0 {
                        self.offer((w, 462), a, step)?;
                    }
                }
            }
        }
        for w in friends(self, 12) {
            let mut homebodies = self.homebodies(team);
            homebodies.retain(|&p| self.can_exit(p));
            if let Some(p) = self.pick(w, 12, "who comes out?", &homebodies, false)? {
                self.fire(w, 12);
                self.come_out(p, false)?;
                let turn = self.turns[team];
                self.affect(Kind::NoMove, p, w, 12, End::Turn(team, turn));
            }
        }
        for w in self.on(153) {
            if w.0 != team && self.may(w, 153, "roll a die to move it?")? {
                self.fire(w, 153);
                let n = self.die()?;
                self.hop((w, 153), w, i64::from(n), false)?;
            }
        }
        for w in self.on(164) {
            let n = self.var(w, 164);
            if w.0 != team && n > 0 && self.offer((w, 164), w, n)? {
                self.set(w, 164, 0);
            }
        }
        for w in self.on(168) {
            let mut allies = self.allies(w);
            allies.retain(|&a| !self.has_key(a));
            if w.0 != team && !self.has_key(w) {
                if let Some(a) = self.pick(w, 168, "swap places with whom?", &allies, true)? {
                    self.fire(w, 168);
                    self.swap_places(w, a);
                }
            }
        }
        for w in self.on(787) {
            if w.0 != team
                && self.team_key(team)
                && self.points(w) >= 4
                && self.may(w, 787, "pay 4 points to duel the next pass twice?")?
            {
                self.fire(w, 787);
                self.pay(w, 4);
                self.spent.remove(&(w, 787));
                self.set(w, 787, 1);
            }
        }
        Ok(())
    }

    /// The owner of a barrier moves one of its pawns a square back.
    pub(super) fn break_barrier(&mut self, by: Who, id: u16, foe: Who) -> Res {
        let Some(pawns) = self.cell(foe).and_then(|c| self.barrier_on(c)) else {
            return Ok(());
        };
        if let Some(p) = self.pick(foe, 0, "which pawn leaves the barrier?", &pawns, false)? {
            self.hop((by, id), p, -1, false)?;
        }
        Ok(())
    }

    /// What abilities do when a turn ends.
    pub(super) fn finish_turn(&mut self) -> Res {
        let team = self.turn;
        if self.known == [0; 16] {
            return Ok(());
        }
        let friends = |game: &Self, id: u16| {
            let mut pawns = game.on(id);
            pawns.retain(|w| w.0 == team);
            pawns
        };
        for w in friends(self, 872) {
            if self.memory.captors.contains(&w.1) {
                self.fire(w, 872);
                self.extra.push(true);
            }
        }
        for w in friends(self, 141) {
            if !self.memory.six {
                self.offer((w, 141), w, 1)?;
            }
        }
        for w in self.any(148) {
            if w.0 == team && !self.memory.six {
                self.set(w, 148, (self.var(w, 148) + 1).min(3));
            }
        }
        for w in friends(self, 404) {
            if self.team_key(team) && !self.has_key(w) && self.points(w) < 6 {
                self.fire(w, 404);
                self.pawn_mut(w).points += 1;
            }
        }
        for w in friends(self, 280) {
            if !self.memory.moved.contains(&w.1) && !self.is_loaded(w) {
                self.fire(w, 280);
                self.shield(w, 280);
            }
        }
        for w in friends(self, 173) {
            if let Some(cell) = self.cell(w) {
                let mut cells = vec![self.shift(cell, 1), self.shift(cell, -1)];
                cells.retain(|&c| self.on_cell(c).is_empty() && !self.is_safe(c));
                if let Some(c) = self.may_pick_cell(w, 173, "leave a snare where?", &cells)? {
                    self.mark(w, 173, c, 0, Some(team));
                }
            }
        }
        for w in friends(self, 868) {
            let start = self.memory.start[w.1].and_then(|p| self.board.track_index(team, p));
            if let Some(start) = start.filter(|&c| Some(c) != self.cell(w) && self.has_room(w, c)) {
                if self.may(w, 868, "go back to where it started the turn?")? {
                    self.fire(w, 868);
                    self.jump(w, start, false)?;
                }
            }
        }
        Ok(())
    }

    /// Lets the player use a bonus.
    pub(super) fn start_bonus(&mut self, bonus: Bonus) -> Res {
        self.bonus = Some(bonus);
        self.wait_to_spend(bonus.n, true);
        Ok(())
    }
}
