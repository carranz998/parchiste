//! Rolls, coming out, and the start and the end of a turn.

use super::*;

impl Match {
    // Rolls.

    /// Applies a roll of the player whose turn it is.
    pub(super) fn rolled(&mut self, value: u32) -> Res {
        let team = self.turn;
        let mut value = value;
        self.memory.rolls += 1;
        for s in self.ours_on(team, Rule::PitySix) {
            if self.var(s.who, s.id) >= s.n {
                self.fire(s.who, s.id);
                self.set(s.who, s.id, 0);
                value = AGAIN_ROLL;
            }
        }
        for s in self.theirs_on(team, Rule::GuessRoll) {
            let sides: Vec<u32> = (0..=6).collect();
            if self.pick_number(s.who, s.id, "guess this roll (0 for no)", &sides)? == value {
                self.offer(s.by(), s.who, s.n)?;
            }
        }
        value = self.foes_meddle(value)?;
        self.roll = Some(value);
        if value == AGAIN_ROLL && !self.quiet {
            self.sixth()?;
        }
        if !self.quiet {
            let mut lucky = self.ours(team, Rule::LuckyRoll);
            if let Some(s) = lucky.find(|s| s.count() == value) {
                self.fire(s.who, s.id);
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
        for s in self.theirs_on(team, Rule::ChooseRollUser) {
            let mut pawns = self.team_on(team);
            pawns.retain(|p| !self.plans(*p, value, false).is_empty());
            if pawns.len() > 1 {
                let text = "which pawn has to use this roll?";
                if let Some(p) = self.pick(s.who, s.id, text, &pawns, true)? {
                    self.fire(s.who, s.id);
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
        for s in self.any(Rule::Hex) {
            // The team it chose.
            if value == AGAIN_ROLL && self.var(s.who, s.id) == team as i64 + 1 {
                self.set(s.who, s.id, 0);
                self.news.push("lost a 6 to a hex".into());
                value = s.count();
            }
        }
        for s in self.theirs_on(team, Rule::ShiftFoeRoll) {
            let less = value.saturating_sub(s.count()).max(1);
            let numbers = [value, less, value + s.count()];
            let new = self.pick_number(s.who, s.id, "change this roll?", &numbers)?;
            if new != value {
                self.fire(s.who, s.id);
                value = new;
            }
        }
        for s in self.theirs_on(team, Rule::RerollFoe) {
            let text = format!("pay {} points to reroll their {value}?", s.n);
            if self.points(s.who) >= s.count() && self.may(s.who, s.id, &text)? {
                self.fire(s.who, s.id);
                self.pay(s.who, s.count());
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
        for s in self.ours_on(team, Rule::PointsOnSix) {
            self.fire(s.who, s.id);
            self.gain(s.who, s.count())?;
        }
        Ok(())
    }

    /// Sends the last pawn used home, unless it is already at the goal.
    pub(super) fn punish(&mut self) -> Res {
        let team = self.turn;
        if let Some(s) = self.ours_on(team, Rule::CancelPenalty).next() {
            self.fire(s.who, s.id);
            return Ok(());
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
        if let Some(s) = self.own(who, Rule::ExitToSafe) {
            for n in 1..=s.reach as i64 {
                let cell = self.shift(start, n);
                if self.barrier_on(cell).is_some() {
                    break;
                }
                if self.is_safe(cell) {
                    exits.push((cell, s.id, who));
                }
            }
        }
        for s in self.ours(team, Rule::ExitHere) {
            if let Some(cell) = self.cell(s.who) {
                exits.push((cell, s.id, s.who));
            }
        }
        for s in self.ours(team, Rule::ExitHereWithin) {
            if let Some(cell) = self.cell(s.who) {
                if self.dist(start, cell) <= s.reach && cell != start {
                    exits.push((cell, s.id, s.who));
                }
            }
        }
        for s in self.hall(Rule::ExitToFirstSafe) {
            if let (true, Some(cell)) = (s.who.0 == team, self.next_safe(start, 1)) {
                exits.push((cell, s.id, s.who));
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
        self.own(who, Rule::ExitOn)
            .filter(|s| (s.count()..=AGAIN_ROLL).contains(&value))
            .map(Source::by)
    }

    /// true if a 5 leaves the choice of not bringing a pawn out.
    pub(super) fn is_five_free(&self) -> bool {
        self.ours_on(self.turn, Rule::FreeFive).next().is_some()
    }

    /// Brings a pawn out with a roll that forces it. true if it did.
    fn try_exit(&mut self, value: u32) -> Res<bool> {
        if value != SPAWN_ROLL {
            for s in self.den(Rule::ExitRoll) {
                let w = s.who;
                if w.0 == self.turn
                    && self.can_exit(w)
                    && self.may(w, s.id, "roll once more to bring it out?")?
                {
                    self.fire(w, s.id);
                    if self.die()? >= s.count() {
                        self.come_out(w, false)?;
                    }
                }
            }
            return Ok(false);
        }
        let team = self.turn;
        for s in self.den(Rule::ExtraRollOnFive) {
            if s.who.0 == team {
                self.fire(s.who, s.id);
                self.again += 1;
                self.encore = self.again < AGAIN_LIMIT;
            }
        }
        if self.is_five_free() {
            return Ok(false);
        }
        let mut pawns = self.homebodies(team);
        pawns.retain(|&p| self.can_exit(p) && self.own(p, Rule::ExtraRollOnFive).is_none());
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
        // Its ability is chosen now.
        if let Some(s) = self.has(who, Rule::PickOnExit) {
            self.fire(who, s.id);
            if let Some(id) = self.pick_unpicked(who, s.id)? {
                self.set_kit(who, vec![id]);
            }
        }
        if let Some(s) = self.has(who, Rule::ExitPoints) {
            self.fire(who, s.id);
            self.gain(who, s.count())?;
        }
        if let Some(s) = self.has(who, Rule::ExitAmbush) {
            let mut foes = self.foes(team);
            foes.retain(|&f| {
                let ahead = self.cell(f).map(|c| self.dist(start, c));
                self.is_lone(f)
                    && ahead.is_some_and(|d| d > 0 && d <= s.reach)
                    && !self.under(Kind::Shield, f)
            });
            if let Some(f) = self.pick(who, s.id, "jump onto which foe?", &foes, true)? {
                self.fire(who, s.id);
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
        if let Some(s) = self.has(who, Rule::ExitSwap) {
            let mut others = self.allies(who);
            others.extend(self.foes(team));
            if let Some(p) = self.pick(who, s.id, "swap places with whom?", &others, true)? {
                self.fire(who, s.id);
                self.swap_places(who, p);
            }
        }
        for s in self.ours(team, Rule::ExitMovesIt) {
            if self.cell(s.who).is_some() {
                self.offer(s.by(), s.who, s.n)?;
            }
        }
        for s in self.goal(Rule::ExitMovesPawn) {
            if s.who.0 == team {
                self.offer(s.by(), who, s.n)?;
            }
        }
        if let Some(s) = self.has(who, Rule::ExitTogether).filter(|_| five) {
            for p in self.homebodies(team) {
                if self.can_exit(p) {
                    self.bring_out(s, p)?;
                }
            }
        }
        Ok(())
    }

    /// Brings a pawn out thanks to an ability. It does not move in this turn.
    fn bring_out(&mut self, by: Source, who: Who) -> Res {
        self.fire(by.who, by.id);
        self.come_out(who, false)?;
        let end = End::Turn(who.0, self.turns[who.0]);
        self.affect(Kind::NoMove, who, by.who, by.id, end);
        Ok(())
    }

    // Turns.

    /// Gives the turn to the next player.
    pub(super) fn next_player(&mut self) -> Res {
        let old = self.turn;
        // Foes that watched the turn.
        for s in self.theirs_on(old, Rule::StepWhenChased) {
            if self.var(s.who, s.id) == 1 {
                self.set(s.who, s.id, 0);
                self.offer(s.by(), s.who, s.n)?;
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
        for s in self.ours(team, Rule::RollIfNoneOut) {
            if self.team_on(team).is_empty() {
                self.fire(s.who, s.id);
                self.extra.push(false);
            }
        }
        for s in self.goal(Rule::TurnPointsForAlly) {
            let mut rich = self.team_on(team);
            rich.retain(|&p| self.points(p) > 0);
            if s.who.0 == team {
                let text = format!("who gets {} point?", s.n);
                if let Some(p) = self.pick(s.who, s.id, &text, &rich, false)? {
                    self.fire(s.who, s.id);
                    self.gain(p, s.count())?;
                }
            }
        }
        if !self.team_key(team) {
            for s in self.ours_on(team, Rule::TurnPoints) {
                self.fire(s.who, s.id);
                self.gain(s.who, s.count())?;
            }
        }
        for s in self.ours_on(team, Rule::DripFeed) {
            let w = s.who;
            let mut near = self.allies_near(w, s.reach);
            near.retain(|&a| self.can_donate(w, a));
            let text = format!("who gets up to {} points?", s.n);
            if let Some(a) = self.pick(w, s.id, &text, &near, true)? {
                let most = self.points(w).min(s.count());
                let numbers: Vec<u32> = (1..=most).rev().collect();
                let n = self.pick_number(w, s.id, "how many?", &numbers)?;
                self.fire(w, s.id);
                self.donate(w, a, Some(n))?;
            }
        }
        for s in self.ours_on(team, Rule::BreakBarrier) {
            let foes = self.foes_near(s.who, s.reach);
            if let Some(f) = foes.into_iter().find(|&f| self.in_barrier(f)) {
                self.fire(s.who, s.id);
                self.break_barrier(s.who, s.id, f)?;
            }
        }
        for s in self.ours_on(team, Rule::BreakBarrierAhead) {
            let foes = self.foes_near(s.who, 1);
            let mut ahead = foes
                .into_iter()
                .filter(|&f| self.ahead(s.who, f) == Some(1));
            if let Some(f) = ahead.find(|&f| self.in_barrier(f)) {
                self.fire(s.who, s.id);
                self.break_barrier(s.who, s.id, f)?;
            }
        }
        for s in self.ours_on(team, Rule::MarkPrey) {
            let mut foes = self.foes(team);
            foes.retain(|&f| self.is_lone(f));
            if let Some(f) = self.pick(s.who, s.id, "mark which foe?", &foes, true)? {
                self.affect(Kind::Prey, f, s.who, s.id, End::Start(team));
            }
        }
        for s in self.ours_on(team, Rule::MoveStoredRoll) {
            let n = self.var(s.who, s.id);
            if n > 0 {
                self.set(s.who, s.id, 0);
                self.hop(s.by(), s.who, n, true)?;
            }
        }
        for s in self.ours_on(team, Rule::SwapBeside) {
            let mut near = self.allies_near(s.who, 1);
            near.retain(|&a| self.next_to(a, s.who));
            if let Some(a) = self.pick(s.who, s.id, "swap places with whom?", &near, true)? {
                self.fire(s.who, s.id);
                self.swap_places(s.who, a);
            }
        }
        for s in self.ours_on(team, Rule::ShieldBeside) {
            let mut near = self.allies_near(s.who, 1);
            near.retain(|&a| self.next_to(a, s.who) && !self.has_key(a));
            if let Some(a) = self.pick(s.who, s.id, "protect whom?", &near, false)? {
                self.fire(s.who, s.id);
                self.shield(a, s.id);
            }
        }
        for s in self.ours_on(team, Rule::StalkCarrier) {
            let mut carriers = self.foes_near(s.who, s.reach);
            carriers.retain(|&f| self.has_key(f));
            if let Some(&f) = carriers.first() {
                let step = self.toward(s.who, f);
                if step != 0 {
                    self.offer(s.by(), s.who, step)?;
                }
            }
        }
        for s in self.ours_on(team, Rule::RallyAllies) {
            for a in self.allies_near(s.who, s.reach) {
                let step = self.toward(a, s.who);
                if step != 0 {
                    self.offer(s.by(), a, step)?;
                }
            }
        }
        for s in self.ours_on(team, Rule::ExitEachTurn) {
            let mut homebodies = self.homebodies(team);
            homebodies.retain(|&p| self.can_exit(p));
            if let Some(p) = self.pick(s.who, s.id, "who comes out?", &homebodies, false)? {
                self.bring_out(s, p)?;
            }
        }
        // The other teams.
        for s in self.theirs_on(team, Rule::RollOnFoeTurn) {
            if self.may(s.who, s.id, "roll a die to move it?")? {
                self.fire(s.who, s.id);
                let n = self.die()?;
                self.hop(s.by(), s.who, i64::from(n), false)?;
            }
        }
        for s in self.theirs_on(team, Rule::MoveStoredRollOnFoeTurn) {
            let n = self.var(s.who, s.id);
            if n > 0 && self.offer(s.by(), s.who, n)? {
                self.set(s.who, s.id, 0);
            }
        }
        for s in self.theirs_on(team, Rule::SwapOnFoeTurn) {
            let mut allies = self.allies(s.who);
            allies.retain(|&a| !self.has_key(a));
            if let Some(a) = self.pick(s.who, s.id, "swap places with whom?", &allies, true)? {
                self.fire(s.who, s.id);
                self.swap_places(s.who, a);
            }
        }
        for s in self.theirs_on(team, Rule::BribeDuel) {
            let text = format!("pay {} points to duel the next pass twice?", s.n);
            if self.team_key(team)
                && self.points(s.who) >= s.count()
                && self.may(s.who, s.id, &text)?
            {
                self.fire(s.who, s.id);
                self.pay(s.who, s.count());
                self.spent.remove(&s.by());
                self.set(s.who, s.id, 1);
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
        for s in self.ours_on(team, Rule::CaptureRoll) {
            if self.memory.captors.contains(&s.who.1) {
                self.fire(s.who, s.id);
                self.extra.push(true);
            }
        }
        if !self.memory.six {
            for s in self.ours_on(team, Rule::MoveIfNoSix) {
                self.offer(s.by(), s.who, s.n)?;
            }
            for s in self.ours(team, Rule::PitySix) {
                let turns = self.var(s.who, s.id) + 1;
                self.set(s.who, s.id, turns.min(s.n));
            }
        }
        for s in self.ours_on(team, Rule::PointsWithKey) {
            if self.team_key(team) && (self.points(s.who) as usize) < s.reach {
                self.fire(s.who, s.id);
                self.pawn_mut(s.who).points += s.count();
            }
        }
        for s in self.ours_on(team, Rule::ShieldIdle) {
            if !self.memory.moved.contains(&s.who.1) {
                self.fire(s.who, s.id);
                self.shield(s.who, s.id);
            }
        }
        for s in self.ours_on(team, Rule::MarkBeside) {
            if let Some(cell) = self.cell(s.who) {
                let mut cells = vec![self.shift(cell, 1), self.shift(cell, -1)];
                cells.retain(|&c| self.on_cell(c).is_empty() && !self.is_safe(c));
                let text = "leave a snare where?";
                if let Some(c) = self.may_pick_cell(s.who, s.id, text, &cells)? {
                    self.mark(s.who, s.id, c, 0, Some(team));
                }
            }
        }
        for s in self.ours_on(team, Rule::Retrace) {
            let w = s.who;
            let start = self.memory.start[w.1].and_then(|p| self.board.track_index(team, p));
            if let Some(start) = start.filter(|&c| Some(c) != self.cell(w) && self.has_room(w, c)) {
                if self.may(w, s.id, "go back to where it started the turn?")? {
                    self.fire(w, s.id);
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
