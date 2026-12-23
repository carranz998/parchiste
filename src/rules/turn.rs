//! Rolls, coming out, and the start and the end of a turn.

use super::*;

impl Match {
    // Rolls.

    /// Applies a roll of the player whose turn it is.
    pub(super) fn rolled(&mut self, value: u32) -> Res {
        let team = self.turn;
        let mut value = value;
        self.memory.dice.push(value);
        self.memory.rolls += 1;
        let first = self.memory.rolls == 1 && self.turns[team] <= 1;
        let friends = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == team);
            pawns
        };
        if first {
            for w in friends(self, 954) {
                self.fire(w, 954);
                value = AGAIN_ROLL;
            }
        }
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
        // Two dice, for the only pawn out.
        for w in friends(self, 131) {
            if self.team_on(team) == [w] && !self.quiet {
                let other = self.die()?;
                let best = self.pick_number(w, 131, "use which die?", &[value, other])?;
                self.fire(w, 131);
                self.quiet = best == AGAIN_ROLL;
                value = best;
            }
        }
        if value == 1 {
            for w in friends(self, 133) {
                if self.cell(w).is_some() && self.may(w, 133, "reroll this 1?")? {
                    self.fire(w, 133);
                    value = self.die()?;
                }
            }
        }
        value = self.foes_meddle(value)?;
        for w in friends(self, 370) {
            // The roll after a bold bank.
            if self.var(w, 370) == 1 {
                self.set(w, 370, 0);
                if value == 1 && self.cell(w).is_some() {
                    self.news
                        .push("rolled a 1, which costs it all it banked".into());
                    self.pawn_mut(w).points = 0;
                    if self.has_key(w) {
                        self.lose_key(w, None, 0)?;
                    }
                }
            }
        }
        self.roll = Some(value);
        self.last_rolls[team] = Some(value);
        if value == AGAIN_ROLL && !self.quiet {
            self.sixth()?;
        }
        if value == 1 && !self.quiet {
            let lucky = friends(self, 87)
                .into_iter()
                .find(|&w| self.on_safe(w))
                .map(|w| (w, 87));
            let key = friends(self, 469)
                .into_iter()
                .find(|&w| self.has_key(w))
                .map(|w| (w, 469));
            if let Some((w, id)) = lucky.or(key) {
                self.fire(w, id);
                self.again += 1;
                self.encore = self.again < AGAIN_LIMIT;
            }
        }
        for w in friends(self, 142) {
            // 1 and 2 are the calls, odd and even; 3 is a right one.
            let call = self.var(w, 142);
            if call == 1 || call == 2 {
                let right = (value % 2 == 1) == (call == 1);
                self.set(w, 142, if right { 3 } else { 0 });
            }
        }
        for w in self.on(160) {
            if w.0 != team && self.may(w, 160, "end this turn now?")? {
                self.fire(w, 160);
                self.encore = false;
                self.extra.clear();
                self.memory.ended = true;
                self.stage = Stage::End;
                self.finish_turn()?;
                return Ok(());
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
        for w in self.on(156) {
            let threat = |p: Who| {
                self.plans(p, value, false)
                    .iter()
                    .any(|plan| self.victims(plan).contains(&w))
            };
            if w.0 != team
                && self.team_on(team).into_iter().any(threat)
                && self.may(w, 156, "make them reroll?")?
            {
                self.fire(w, 156);
                value = self.die()?;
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
        if self
            .any(146)
            .iter()
            .any(|&w| w.0 == team && self.cell(w).is_some())
        {
            self.encore = false;
        }
        for w in self.on(789) {
            if self.encore
                && w.0 != team
                && self.points(w) >= 3
                && self.may(w, 789, "pay 3 points to cancel their extra roll?")?
            {
                self.fire(w, 789);
                self.pay(w, 3);
                self.encore = false;
            }
        }
        for w in self.on(117) {
            if w.0 == team {
                self.fire(w, 117);
                self.gain((w, 117), w, 1)?;
            }
        }
        for w in self.on(123) {
            if w.0 == team && self.encore && self.may(w, 123, "take two extra rolls?")? {
                self.fire(w, 123);
                self.extra.push(false);
            }
        }
        for w in self.on(127) {
            let free = !self.team_key(team);
            if w.0 == team
                && self.encore
                && free
                && self.may(w, 127, "bank 2 points instead of rolling again?")?
            {
                self.fire(w, 127);
                self.gain((w, 127), w, 2)?;
                self.encore = false;
            }
        }
        if self.again == 2 {
            for w in self.on(90) {
                if w.0 == team {
                    self.offer((w, 90), w, 6)?;
                }
            }
        }
        Ok(())
    }

    /// Sends the last pawn used home, unless it is already at the goal.
    pub(super) fn punish(&mut self) -> Res {
        let team = self.turn;
        for w in self.on(122) {
            if w.0 != team {
                self.offer((w, 122), w, 6)?;
            }
        }
        for w in self.on(113) {
            if w.0 == team {
                self.fire(w, 113);
                self.hop((w, 113), w, 10, true)?;
                return Ok(());
            }
        }
        for w in self.goal(735) {
            if w.0 == team {
                self.fire(w, 735);
                return Ok(());
            }
        }
        for w in self.on(112) {
            if w.0 == team {
                self.fire(w, 112);
                return Ok(());
            }
        }
        let Some(mut who) = self.last_used.map(|p| (team, p)) else {
            return Ok(());
        };
        if self.at_goal(who) || self.at_home(who) {
            return Ok(());
        }
        if self.has(who, 109) {
            self.fire(who, 109);
            return Ok(());
        }
        if self.has(who, 118) {
            self.fire(who, 118);
            self.pawn_mut(who).points = 0;
            if self.has_key(who) {
                self.lose_key(who, None, 0)?;
            }
            self.hop((who, 118), who, 6, true)?;
            return Ok(());
        }
        for w in self.on(110) {
            if w.0 == team && w != who && self.may(w, 110, "go home in its place?")? {
                self.fire(w, 110);
                who = w;
            }
        }
        self.news.push(format!(
            "rolled a third {AGAIN_ROLL}, which sent pawn {} home",
            self.name(who)
        ));
        if self.has_key(who) {
            let mut keeper = None;
            for w in self.on(506) {
                let allies = self.allies(who);
                if w.0 == team && !allies.is_empty() {
                    self.fire(w, 506);
                    keeper = self.pick(w, 506, "who gets the key?", &allies, false)?;
                }
            }
            match keeper {
                Some(ally) => self.move_key(who, ally)?,
                None => self.lose_key(who, None, 0)?,
            }
        }
        self.send_home(who);
        for w in self.any(125) {
            let mut homebodies = vec![who];
            homebodies.retain(|&p| self.can_exit(p));
            if w.0 == team && !homebodies.is_empty() && self.may(w, 125, "bring it out again?")? {
                self.fire(w, 125);
                self.come_out(who, false)?;
            }
        }
        Ok(())
    }

    // Coming out.

    /// The squares where a pawn at home can come out: its start, or others that
    /// abilities add.
    fn exits(&self, who: Who) -> Vec<(usize, u16, Who)> {
        let team = who.0;
        let mut exits = Vec::new();
        if self.under(Kind::NoExit, who) {
            return exits;
        }
        let start = self.start(team);
        let blocked = self
            .on(35)
            .iter()
            .any(|&w| w.0 != team && self.cell(w) == Some(start) && !self.is_proof(who));
        if !blocked {
            exits.push((start, 0, who));
        }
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
        if self.own(who, 248) && self.var(who, 248) > 0 {
            let cell = self.var(who, 248) as usize - 1;
            if self.on_cell(cell).is_empty() {
                exits.push((cell, 248, who));
            }
        }
        for w in self.on(861) {
            let Some(cell) = self.cell(w) else { continue };
            if w.0 == team && cell != start && self.is_start(cell) {
                exits.push((cell, 861, w));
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
            back: false,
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
        let team = who.0;
        if self.under(Kind::AnyExit, who) {
            return self.effect(Kind::AnyExit, who).map(|e| (e.by, e.ability));
        }
        if self.var(who, 185) == 1 {
            // It needs a 6 now.
            return (value == AGAIN_ROLL).then_some((who, 0));
        }
        let others_out = Self::of(team).all(|p| p == who || !self.at_home(p));
        let high = (4..=6).contains(&value);
        let own = [
            (1, true),
            (19, value == 1),
            (20, value == AGAIN_ROLL),
            (21, high && others_out),
            (22, value % 2 == 1 && self.is_late(team)),
            (31, high),
        ];
        if let Some(&(id, _)) = own.iter().find(|&&(id, when)| when && self.own(who, id)) {
            return Some((who, id));
        }
        let friends = |id: u16| self.any(id).into_iter().find(|w| w.0 == team);
        if high && self.team_on(team).is_empty() {
            if let Some(w) = friends(36) {
                return Some((w, 36));
            }
        }
        if value == AGAIN_ROLL {
            if let Some(w) = self.hall(701).into_iter().find(|w| w.0 == team) {
                return Some((w, 701));
            }
            let start = self.start(team);
            if let Some(w) = friends(901).filter(|&w| self.cell(w) == Some(start)) {
                return Some((w, 901));
            }
        }
        if value == 4 {
            return self
                .hall(739)
                .into_iter()
                .find(|w| w.0 == team)
                .map(|w| (w, 739));
        }
        None
    }

    /// true if a 5 leaves the choice of not bringing a pawn out.
    pub(super) fn is_five_free(&self, value: u32) -> bool {
        let team = self.turn;
        let friends = |id: u16| self.any(id).into_iter().any(|w| w.0 == team);
        let hands = self.on(531).into_iter().any(|w| {
            w.0 == team
                && self.has_key(w)
                && self
                    .allies(w)
                    .iter()
                    .any(|&a| self.throw_from(w, a, value).is_some())
        });
        let start = self.start(team);
        let crashed = self
            .on(859)
            .iter()
            .any(|&w| w.0 != team && self.cell(w) == Some(start));
        (friends(410) && self.team_key(team))
            || hands
            || crashed
            || self.on(26).iter().any(|w| w.0 == team)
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
        if self.is_five_free(value) {
            return Ok(false);
        }
        let mut pawns = self.homebodies(team);
        pawns.retain(|&p| self.can_exit(p) && !self.own(p, 2) && self.var(p, 185) == 0);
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
        self.set(who, 185, 0);
        self.set(who, 248, 0);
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
            self.deposit(who, points, None)?;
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
        if has(self, 23) {
            self.set(who, 23, 1);
        }
        if has(self, 7) && !self.team_key(team) {
            self.fire(who, 7);
            self.gain((who, 7), who, 10)?;
        }
        if has(self, 491) && self.var(who, 491) == 1 {
            self.fire(who, 491);
            self.set(who, 491, 0);
            self.gain((who, 491), who, 10)?;
        }
        if has(self, 9) && !self.has_key(who) {
            self.fire(who, 9);
            self.set(who, 9, 3);
        }
        if has(self, 13) && team == self.turn {
            self.fire(who, 13);
            self.extra.extend([true; 3]);
        }
        if has(self, 10) {
            for f in self.foes(team) {
                let ahead = self.cell(f).map(|c| self.dist(start, c));
                if ahead.is_some_and(|d| d > 0 && d <= 6) && self.is_lone(f) {
                    self.fire(who, 10);
                    self.hop((who, 10), f, -6, false)?;
                }
            }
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
                if let (Some(cell), true) = (cell, self.strike(who, 5, f)?) {
                    self.jump(who, cell, false)?;
                    let bonus = Bonus {
                        n: CAPTURE_BONUS,
                        earner: who.1,
                        capture: true,
                        own: false,
                    };
                    self.award(team, bonus, Some(cell))?;
                }
            }
        }
        if has(self, 8) {
            let mut others = self.allies(who);
            others.extend(self.foes(team));
            if let Some(p) = self.pick(who, 8, "swap places with whom?", &others, true)? {
                self.fire(who, 8);
                self.swap_places(who, 8, who, p)?;
            }
        }
        if has(self, 15) && !self.team_key(team) {
            for a in self.allies(who) {
                if self.can_donate(a, who)
                    && self.may(a, 15, &format!("give its {} points?", self.points(a)))?
                {
                    self.fire(who, 15);
                    self.donate(a, who, None)?;
                }
            }
        }
        if has(self, 16) {
            self.offer_all((who, 16), 6)?;
        }
        if has(self, 24) {
            if let Some(&mate) = self.mates(who).first() {
                self.offer((who, 24), mate, 5)?;
            }
        }
        if has(self, 28) && !self.team_key(team) {
            let allies = self.allies(who);
            if let Some(a) = self.pick(who, 28, "who gets 2 points?", &allies, false)? {
                self.fire(who, 28);
                self.gain((who, 28), a, 2)?;
            }
        }
        if has(self, 825) {
            let mut allies = self.allies(who);
            allies.retain(|&a| self.can_donate(a, who));
            if let Some(a) = self.pick(who, 825, "who gives it points?", &allies, true)? {
                self.fire(who, 825);
                self.donate(a, who, None)?;
            }
        }
        for w in friends(self, 902) {
            if w != who && self.cell(w) == Some(start) {
                self.fire(w, 902);
                self.shield(who, 902);
            }
        }
        for w in friends(self, 751) {
            if self.cell(w).is_some() && self.points(w) >= 10 && !self.team_key(team) && w != who {
                self.fire(w, 751);
                self.gain((w, 751), who, 1)?;
            }
        }
        for w in friends(self, 798) {
            if self.cell(w).is_some() && w != who && self.can_donate(w, who) {
                let numbers: Vec<u32> = (0..=self.points(w).min(3)).collect();
                let n = self.pick_number(w, 798, "give it how many points?", &numbers)?;
                if n > 0 {
                    self.fire(w, 798);
                    self.donate(w, who, Some(n))?;
                }
            }
        }
        for w in friends(self, 11) {
            if self.cell(w).is_some() {
                self.offer((w, 11), w, 10)?;
            }
        }
        for w in friends(self, 858) {
            if w != who && self.cell(w) == Some(start) {
                self.offer((w, 858), who, 3)?;
            }
        }
        for w in self.goal(727) {
            if w.0 == team {
                self.offer((w, 727), who, 2)?;
            }
        }
        if five {
            for w in friends(self, 516) {
                if self.has_key(w) && self.cell(w).is_some() {
                    let passed = self.offer_throw(w, 2, 516, None)?;
                    if passed {
                        self.fire(w, 516);
                    }
                }
            }
            if has(self, 4) {
                for p in self.homebodies(team) {
                    if self.can_exit(p) {
                        self.fire(who, 4);
                        self.come_out(p, false)?;
                        let turn = self.turns[team];
                        self.affect(Kind::NoMove, p, who, 4, End::Turn(team, turn));
                    }
                }
            }
        }
        // The other teams.
        for w in self.on(859) {
            if w.0 != team && self.cell(w) == self.cell(who) && self.cell(w) == Some(start) {
                self.fire(w, 859);
                self.strike(w, 859, who)?;
            }
        }
        for w in self.any(34) {
            if w.0 != team
                && self.cell(who).is_some()
                && self.may(w, 34, "send that pawn back home?")?
            {
                self.fire(w, 34);
                self.strike(w, 34, who)?;
            }
        }
        for w in self.den(29) {
            if w.0 != team && self.can_exit(w) && self.may(w, 29, "come out too?")? {
                self.fire(w, 29);
                self.come_out(w, false)?;
            }
        }
        Ok(())
    }

    // Turns.

    /// Gives the turn to the next player.
    pub(super) fn next_player(&mut self) -> Res {
        let old = self.turn;
        let players = self.pawns.len();
        // Foes that watched the turn.
        for w in self.on(890) {
            if w.0 != old && self.var(w, 890) == 1 {
                self.set(w, 890, 0);
                self.offer((w, 890), w, 1)?;
            }
        }
        let turn = self.turns[old];
        self.expire(|e| e == End::Now || matches!(e, End::Turn(p, n) if p == old && n <= turn));
        for w in self.on(9) {
            if w.0 == old && self.var(w, 9) > 0 {
                self.set(w, 9, self.var(w, 9) - 1);
            }
        }
        self.return_loans();
        for _ in 0..players * 4 {
            if let Some(player) = self.extra_turns.pop() {
                self.following.get_or_insert((old + 1) % players);
                self.turn = player;
            } else {
                self.turn = self.following.take().unwrap_or((self.turn + 1) % players);
            }
            if self.skips[self.turn] == 0 {
                break;
            }
            // It still counts, so what lasts until then ends.
            let player = self.turn;
            self.skips[player] -= 1;
            self.turns[player] += 1;
            self.news
                .push(format!("player {} misses a turn", player + 1));
            let turn = self.turns[player];
            self.expire(|e| e == End::Start(player) || e == End::Turn(player, turn));
            self.tokens.retain(|t| t.until != Some(player));
        }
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
        for (place, pawn) in self.memory.start.iter_mut().zip(self.pawns[team]) {
            *place = pawn.progress;
        }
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
        let mut late = Vec::new();
        self.late.retain(|&(p, b)| {
            if p == team {
                late.push(b);
            }
            p != team
        });
        self.bonuses.extend(late);
        for p in Self::of(team) {
            self.set(p, 379, 0);
            self.set(p, 821, 0);
            // A foe pushed it back.
            let due = self.var(p, 1009);
            if due > 0 {
                self.set(p, 1009, 0);
                self.fire(p, 1009);
                self.hop((p, 1009), p, due, false)?;
            }
        }
        for (id, plain) in [(134, false), (508, false)] {
            for w in self.any(id) {
                if w.0 == team && self.var(w, id) == 1 {
                    self.fire(w, id);
                    self.set(w, id, 0);
                    self.extra.push(plain);
                }
            }
        }
        for w in self.any(149) {
            if w.0 == team && self.team_on(team).is_empty() {
                self.fire(w, 149);
                self.extra.push(false);
            }
        }
        for w in self.any(993) {
            if w.0 == team && self.is_last(team) {
                self.fire(w, 993);
                if let Some(id) = self.pick_unpicked(w, 993)? {
                    self.set_kit(w, vec![id]);
                }
            }
        }
        for w in self.any(689) {
            let last = self.board.trip_length() - 1;
            if w.0 == team && self.pawn(w).progress == Some(last) && self.inside(w) {
                self.fire(w, 689);
                self.hop((w, 689), w, 1, false)?;
            }
        }
        for w in self.goal(726) {
            let mut rich = self.team_on(team);
            rich.retain(|&p| self.points(p) > 0);
            if w.0 == team && !self.team_key(team) {
                if let Some(p) = self.pick(w, 726, "who gets 1 point?", &rich, false)? {
                    self.fire(w, 726);
                    self.gain((w, 726), p, 1)?;
                }
            }
        }
        // Points.
        for w in friends(self, 344) {
            let n = self.var(w, 344);
            if n > 0 && !self.team_key(team) {
                self.set(w, 344, 0);
                self.fire(w, 344);
                self.deposit(w, n as u32, None)?;
            }
        }
        for w in friends(self, 372) {
            self.fire(w, 372);
            if self.die()? == 6 {
                self.gain((w, 372), w, 2)?;
            }
        }
        if !self.team_key(team) {
            for w in friends(self, 792) {
                let mate = self.mates(w).into_iter().find(|&m| self.points(m) > 0);
                if let Some(mate) = mate {
                    self.fire(w, 792);
                    self.gain((w, 792), mate, 1)?;
                }
            }
            for w in friends(self, 818) {
                if (5..=9).contains(&self.points(w)) {
                    self.fire(w, 818);
                    self.gain((w, 818), w, 1)?;
                }
            }
            for w in friends(self, 867) {
                if self.on_safe(w) {
                    self.fire(w, 867);
                    self.gain((w, 867), w, 1)?;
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
        // Foes.
        for w in friends(self, 82) {
            let mut foes = self.foes_near(w, 3);
            foes.retain(|&f| self.is_lone(f) && self.ahead(w, f).is_some_and(|d| d > 0 && d <= 3));
            if let Some(&f) = foes.first() {
                self.fire(w, 82);
                self.hop((w, 82), f, -1, false)?;
            }
        }
        for w in friends(self, 864) {
            let mut foes = self.foes_near(w, 1);
            foes.retain(|&f| self.is_lone(f) && self.ahead(w, f) == Some(1));
            if let Some(&f) = foes.first() {
                self.fire(w, 864);
                self.hop((w, 864), f, -1, false)?;
            }
        }
        for (id, reach) in [(314, 6), (889, 1)] {
            for w in friends(self, id) {
                let barrier = self
                    .foes_near(w, reach)
                    .into_iter()
                    .filter(|&f| id == 314 || self.ahead(w, f) == Some(1))
                    .find(|&f| self.in_barrier(f) && !self.is_fortified(f));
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
        // Itself and its allies.
        for w in friends(self, 145) {
            // The die says it cannot move this turn.
            if self.var(w, 145) == 2 {
                self.set(w, 145, 0);
                let turn = self.turns[team];
                self.affect(Kind::NoMove, w, w, 145, End::Turn(team, turn));
            }
        }
        for w in friends(self, 55) {
            let n = self.var(w, 55);
            if n > 0 {
                self.set(w, 55, 0);
                self.hop((w, 55), w, n, true)?;
            }
        }
        for w in friends(self, 69) {
            self.fire(w, 69);
            self.hop((w, 69), w, 3, false)?;
        }
        for w in friends(self, 59) {
            let labels = ["No", "1 forward", "1 back"].map(String::from);
            let step = match self.pick_label(w, 59, "move it?", &labels)? {
                1 => 1,
                2 => -1,
                _ => continue,
            };
            self.fire(w, 59);
            if self.hop((w, 59), w, step, false)? {
                self.set(w, 59, i64::from(self.turns[team]));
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
                self.swap_places(w, 865, w, a)?;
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
        // In the foes' turn.
        for w in self.on(152) {
            if w.0 == team {
                continue;
            }
            let mut allies: Vec<Who> = self
                .gifts_of(w.0)
                .into_iter()
                .filter(|g| g.0 == w)
                .map(|g| g.1)
                .collect();
            allies.dedup();
            if let Some(a) = self.pick(w, 152, "give what it holds to whom?", &allies, true)? {
                self.fire(w, 152);
                self.give(w, a)?;
            }
        }
        for w in self.on(164) {
            let n = self.var(w, 164);
            if w.0 != team && n > 0 && self.offer((w, 164), w, n)? {
                self.set(w, 164, 0);
            }
        }
        for w in self.on(165) {
            let safe = self.cell(w).and_then(|c| self.next_safe(c, 1));
            if let (true, Some(safe)) = (w.0 != team, safe) {
                if self.has_room(w, safe) && self.may(w, 165, "move to the next safe square?")? {
                    self.fire(w, 165);
                    self.jump(w, safe, false)?;
                }
            }
        }
        for w in self.on(168) {
            let mut allies = self.allies(w);
            allies.retain(|&a| !self.has_key(a));
            if w.0 != team && !self.has_key(w) {
                if let Some(a) = self.pick(w, 168, "swap places with whom?", &allies, true)? {
                    self.fire(w, 168);
                    self.swap_places(w, 168, w, a)?;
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

    /// true if foe abilities cannot break the barrier a pawn is in.
    pub(super) fn is_fortified(&self, who: Who) -> bool {
        self.cell(who)
            .and_then(|c| self.barrier_on(c))
            .is_some_and(|b| b.iter().any(|&p| self.has(p, 332) || self.is_proof(p)))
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
        for w in friends(self, 106) {
            if !self.memory.used.contains(&w.1) && self.points(w) < 5 && !self.team_key(team) {
                self.fire(w, 106);
                self.gain((w, 106), w, 1)?;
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
        for w in friends(self, 869) {
            if self.on_safe(w) {
                self.fire(w, 869);
                self.affect(Kind::Closed, w, w, 869, End::Start(team));
            }
        }
        for w in friends(self, 870) {
            if let Some(cell) = self.cell(w) {
                let next = self.shift(cell, 1);
                self.mark(w, 870, next, 0, Some(team));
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
        for w in friends(self, 871) {
            if let Some(cell) = self.cell(w) {
                let cells: Vec<usize> = (-3..=3)
                    .filter(|&n| n != 0)
                    .map(|n| self.shift(cell, n))
                    .collect();
                if let Some(c) =
                    self.pick_cell(w, 871, "which square is closed to passes?", &cells)?
                {
                    self.fire(w, 871);
                    self.mark(w, 871, c, 0, Some(team));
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
    pub(super) fn start_bonus(&mut self, mut bonus: Bonus) -> Res {
        let team = self.turn;
        for w in self.on(239) {
            if w.0 == team && self.may(w, 239, &format!("gamble the bonus of {}?", bonus.n))? {
                self.fire(w, 239);
                bonus.n = if self.die()? <= 3 {
                    bonus.n / 2
                } else {
                    bonus.n + 10
                };
            }
        }
        self.bonus = Some(bonus);
        self.wait_to_spend(bonus.n, true);
        Ok(())
    }
}
