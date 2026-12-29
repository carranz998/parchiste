//! Rolls, coming out, and the start and the end of a turn.

use super::*;

impl Match {
    // Rolls.

    /// Applies a roll of the player whose turn it is.
    pub(super) fn rolled(&mut self, value: u32) -> Res {
        let team = self.turn;
        let mut value = value;
        self.memory.rolls += 1;
        for s in self.theirs_on(team, Rule::GuessRoll) {
            let sides: Vec<u32> = (0..=6).collect();
            if self.pick_number(s.who, s.id, "guess this roll (0 for no)", &sides)? == value {
                self.offer(s.by(), s.who, s.n)?;
            }
        }
        value = self.foes_meddle(value)?;
        self.roll = Some(value);
        if value == AGAIN_ROLL && !self.quiet {
            self.sixth();
        }
        for s in self.theirs_on(team, Rule::CancelSix) {
            let text = format!("pay {} points to cancel their extra roll?", s.n);
            if self.encore
                && value == AGAIN_ROLL
                && self.points(s.who) >= s.count()
                && self.may(s.who, s.id, &text)?
            {
                self.fire(s.who, s.id);
                self.pay(s.who, s.count());
                self.encore = false;
            }
        }
        // What was banked is at stake.
        for s in self.ours_on(team, Rule::LoseOnOne) {
            if self.var(s.who, s.id) == 1 {
                self.set(s.who, s.id, 0);
                if value == 1 {
                    self.fire(s.who, s.id);
                    self.pawn_mut(s.who).points = 0;
                    if self.has_key(s.who) {
                        self.lose_key(s.who)?;
                    }
                }
            }
        }
        for s in self.theirs_on(team, Rule::EndFoeTurn) {
            let text = format!("end their turn before they use the {value}?");
            if self.may(s.who, s.id, &text)? {
                self.fire(s.who, s.id);
                self.again = 0;
                self.encore = false;
                self.extra.clear();
                self.rests.clear();
                self.selected = None;
                return self.after_action();
            }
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
        for s in self.armed(Rule::Hex) {
            // The team it chose.
            if value == AGAIN_ROLL && self.var(s.who, s.id) == team as i64 + 1 {
                self.set(s.who, s.id, 0);
                self.news.push("lost a 6 to a hex".into());
                value = s.count();
            }
        }
        for s in self.theirs_on(team, Rule::RerollCapture) {
            let captures = self.team_on(team).into_iter().any(|p| {
                let plans = self.plans(p, value, false);
                plans
                    .iter()
                    .any(|plan| plan.over == Some(s.who) || self.victims(plan).contains(&s.who))
            });
            if captures && self.may(s.who, s.id, &format!("make them reroll their {value}?"))? {
                self.fire(s.who, s.id);
                value = self.die()?;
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
    pub(super) fn sixth(&mut self) {
        self.again += 1;
        self.encore = self.again < AGAIN_LIMIT;
    }

    /// Sends the last pawn used home, unless it is already at the goal.
    pub(super) fn punish(&mut self) -> Res {
        let team = self.turn;
        if let Some(s) = self.ours_on(team, Rule::HatTrick).next() {
            self.fire(s.who, s.id);
            self.hop(s.by(), s.who, s.n, true)?;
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
        if let Some(s) = self.own(who, Rule::ExitWhereLost) {
            // The square plus 1, as 0 is none.
            if let Ok(cell) = usize::try_from(self.var(who, s.id) - 1) {
                if cell != start && self.on_cell(cell).is_empty() && self.can_stop(who, cell) {
                    exits.push((cell, s.id, who));
                }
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

    /// true if a 5 leaves the choice of not bringing a pawn out.
    pub(super) fn is_five_free(&self) -> bool {
        let start = self.start(self.turn);
        self.theirs_on(self.turn, Rule::CatchExits)
            .any(|s| self.cell(s.who) == Some(start))
    }

    /// Brings a pawn out with a roll that forces it. true if it did.
    fn try_exit(&mut self, value: u32) -> Res<bool> {
        if value != SPAWN_ROLL {
            return Ok(false);
        }
        let team = self.turn;
        if self.is_five_free() {
            return Ok(false);
        }
        let mut pawns = self.homebodies(team);
        pawns.retain(|&p| self.can_exit(p));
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
        self.come_out(who)?;
        Ok(true)
    }

    /// Brings a pawn out.
    pub(super) fn come_out(&mut self, who: Who) -> Res {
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
        if let Some(id) = self.holds(who, Rule::ExitWhereLost) {
            self.set(who, id, 0);
        }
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
        for s in self.theirs_on(team, Rule::CatchExits) {
            if self.cell(s.who) == Some(start) && self.with(s.who, who) {
                self.fire(s.who, s.id);
                self.strike(who)?;
            }
        }
        if self.cell(who).is_none() {
            return Ok(());
        }
        self.after_exit(who)?;
        if self.cell(who).is_some() {
            self.landed(who, None)?;
        }
        Ok(())
    }

    /// What abilities do when a pawn comes out.
    fn after_exit(&mut self, who: Who) -> Res {
        let team = who.0;
        let start = self.start(team);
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
                    && self.can_target(who, f)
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
            others.retain(|&p| self.can_target(who, p));
            if let Some(p) = self.pick(who, s.id, "swap places with whom?", &others, true)? {
                self.fire(who, s.id);
                self.swap_places(who, p);
            }
        }
        if let Some(s) = self.has(who, Rule::ExitRolls).filter(|_| team == self.turn) {
            self.fire(who, s.id);
            // Their 6s are just a number.
            self.extra.extend(vec![true; s.n as usize]);
        }
        if let Some(s) = self.has(who, Rule::ExitMovesAllies) {
            self.offer_all(s.by(), s.n)?;
        }
        for s in self.ours(team, Rule::ExitMovesIt) {
            if self.cell(s.who).is_some() {
                self.offer(s.by(), s.who, s.n)?;
            }
        }
        Ok(())
    }

    /// Brings a pawn out thanks to an ability. It does not move in this turn.
    fn bring_out(&mut self, by: Source, who: Who) -> Res {
        self.fire(by.who, by.id);
        self.come_out(who)?;
        let end = End::Turn(who.0, self.turns[who.0]);
        self.affect(Kind::NoMove, who, by.who, by.id, end);
        Ok(())
    }

    // Turns.

    /// Gives the turn to the next player.
    pub(super) fn next_player(&mut self) -> Res {
        let old = self.turn;
        let turn = self.turns[old];
        self.expire(|e| e == End::Now || matches!(e, End::Turn(p, n) if p == old && n <= turn));
        self.return_loans();
        let again = self.memory.again;
        if !again {
            self.turn = (old + 1) % self.pawns.len();
        }
        while self.skips(self.turn) {
            let team = self.turn;
            self.news.push(format!("player {} skips a turn", team + 1));
            // As if it had started and ended.
            self.turns[team] += 1;
            let turn = self.turns[team];
            self.renew(team);
            self.expire(|e| matches!(e, End::Turn(p, n) if p == team && n <= turn));
            self.turn = (team + 1) % self.pawns.len();
        }
        self.begin(again && self.turn == old)
    }

    fn expire(&mut self, over: impl Fn(End) -> bool) {
        self.effects.retain(|e| !over(e.end));
    }

    /// true if the next turn of a player is skipped.
    fn skips(&self, player: usize) -> bool {
        let next = self.next_turn(player);
        self.effects
            .iter()
            .any(|e| e.kind == Kind::Skip && e.who.0 == player && e.end == next)
    }

    /// Ends what lasts until the turn of a player starts.
    fn renew(&mut self, team: usize) {
        self.expire(|e| e == End::Start(team));
        self.tokens.retain(|t| t.until != Some(team));
        self.spent
            .retain(|&(w, _), limit| w.0 != team || *limit != Limit::Turn);
    }

    /// Starts the turn of a player, `gifted` if an ability gave it.
    pub(super) fn begin(&mut self, gifted: bool) -> Res {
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
        self.rests.clear();
        self.barred.clear();
        self.memory = TurnMemory {
            gifted,
            ..TurnMemory::default()
        };
        self.turns[team] += 1;
        self.renew(team);
        self.memory.start = self.pawns[team].iter().map(|p| p.progress).collect();
        if self.known == [0; 16] {
            return Ok(());
        }
        self.start_effects(team)
    }

    /// What abilities do when the turn of their team starts.
    fn start_effects(&mut self, team: usize) -> Res {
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
        for s in self.ours_on(team, Rule::BreakBarrier) {
            let foes = self.foes_near(s.who, s.reach);
            if let Some(f) = foes.into_iter().find(|&f| self.in_barrier(f)) {
                self.fire(s.who, s.id);
                self.break_barrier(s.who, s.id, f)?;
            }
        }
        for s in self.ours_on(team, Rule::MarkPrey) {
            let mut foes = self.foes(team);
            foes.retain(|&f| self.is_lone(f) && self.can_target(s.who, f));
            if let Some(f) = self.pick(s.who, s.id, "mark which foe?", &foes, true)? {
                self.affect(Kind::Prey, f, s.who, s.id, End::Start(team));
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
        for s in self.theirs_on(team, Rule::FleeOnFoeTurn) {
            let safe = self.cell(s.who).and_then(|c| self.next_safe(c, 1));
            if let Some(safe) = safe.filter(|&c| self.has_room(s.who, c)) {
                if self.may(s.who, s.id, "move to the next safe square?")? {
                    self.fire(s.who, s.id);
                    self.jump(s.who, safe, false)?;
                }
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
                    self.mark(s.who, s.id, c, Some(team));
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
