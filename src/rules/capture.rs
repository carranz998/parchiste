//! Capturing: who can be, what they can do about it and what comes of it.

use super::ask::Res;
use super::catalog::AbilityRef;
use super::changes::Rule;
use super::effects::{End, Kind, Token};
use super::model::{Pawn, Who, CAPTURE_BONUS, SQUARE_CAPACITY, TEAM};
use super::moves::Plan;
use super::query::Source;
use super::turn_state::Bonus;
use super::Match;

/// What a pawn about to be captured does to the capture.
pub(super) enum Reply {
    /// The move goes on, though it can end somewhere else.
    None,
    /// The move has to be another one.
    Again,
}

impl Match {
    /// The square a move ends on, if it is on the track.
    fn end_of(&self, plan: &Plan) -> Option<usize> {
        self.board.track_index(plan.who.0, plan.to)
    }

    /// The foes captured by a move that ends on them: a carrier anywhere on the
    /// track, and any other pawn off the safe squares and not in a barrier.
    pub(super) fn victims(&self, plan: &Plan) -> Vec<Who> {
        let who = plan.who;
        let Some(cell) = self.end_of(plan).filter(|_| plan.capture) else {
            return Vec::new();
        };
        let mut pawns = self.pawns_at(who.0, plan.to, Some(who));
        let barrier = self.is_barrier(&pawns);
        if barrier && self.can_split(who, &pawns, cell) {
            pawns.retain(|&p| !self.is_shielded(p, plan));
            pawns.truncate(1);
            return pawns;
        }
        // A carrier does not protect its teammate, but it takes the capture.
        let carried: Vec<usize> = pawns
            .iter()
            .filter(|&&p| self.has_key(p))
            .map(|p| p.0)
            .collect();
        pawns.retain(|&p| {
            p.0 != who.0
                && (self.has_key(p) || !(barrier || carried.contains(&p.0)))
                && self.is_open(p, who, cell).is_some()
                && !self.is_shielded(p, plan)
        });
        pawns
    }

    /// true if a pawn can capture one of the two of a foe barrier.
    fn can_split(&self, who: Who, pawns: &[Who], cell: usize) -> bool {
        self.has(who, Rule::SplitBarrier).is_some()
            && pawns.iter().all(|&p| p.0 != who.0 && !self.has_key(p))
            && !self.is_safe(cell)
    }

    /// Whether a pawn on a square can be captured there by an attacker, and if
    /// so, the ability that makes it possible, which gives no bonus, if one does, and
    /// whose it is.
    pub(super) fn is_open(
        &self,
        foe: Who,
        who: Who,
        cell: usize,
    ) -> Option<(Who, Option<AbilityRef>)> {
        let plain = Some((who, None));
        let beside = self.has(foe, Rule::SafeBeside).is_some()
            && [1, -1].iter().any(|&n| self.is_safe(self.shift(cell, n)));
        // Nobody is safe while it shuts a foe's gate.
        let shuts = self.has(foe, Rule::BlockGate).is_some()
            && self.others(foe.0).any(|p| self.gate(p) == cell);
        let safe = (self.is_safe(cell) || beside) && !shuts;
        if self.has_key(foe) && !(safe && self.has(foe, Rule::SafeWithKey).is_some()) {
            return plain;
        }
        if !safe {
            return plain;
        }
        self.has(who, Rule::CaptureOnSafe)
            .map(|s| (s.who, Some(s.ability)))
    }

    /// true if an ability or an effect makes a capture impossible.
    pub(super) fn is_shielded(&self, foe: Who, plan: &Plan) -> bool {
        if self.cell(foe).is_none() || self.under(Kind::Shield, foe) {
            return true;
        }
        // Its own abilities.
        let low = |s: Source| i64::from(plan.roll) < s.n;
        if self.has(foe, Rule::Guard).is_some()
            || self.has(foe, Rule::GuardFromRolls).is_some_and(low)
            || self
                .has(foe, Rule::GuardFromLeaders)
                .is_some_and(|s| self.homes(plan.who.0) as i64 >= s.n)
        {
            return true;
        }
        // Its allies'.
        !self.has_key(foe)
            && (self
                .ours_on(foe.0, Rule::GuardBeside)
                .any(|s| self.next_to(s.who, foe))
                || self
                    .ours_on(foe.0, Rule::GuardLine)
                    .any(|s| self.in_line(foe) && self.near(s.who, foe, 2)))
    }

    /// Asks a pawn about to be captured, and its team, what they do.
    pub(super) fn reply(&mut self, plan: &mut Plan, foe: Who) -> Res<Reply> {
        let who = plan.who;
        let Some(cell) = self.cell(foe) else {
            return Ok(Reply::None);
        };
        let key = self.has_key(foe);
        for s in self.ours_on(foe.0, Rule::StopCapture) {
            if self.may(s.who, s.ability, "stop this capture?")? {
                self.fire(s.who, s.ability);
                return Ok(Reply::Again);
            }
        }
        if key {
            for s in self.ours_on(foe.0, Rule::Bodyguard) {
                if self.with(s.who, foe) {
                    self.fire(s.who, s.ability);
                    self.shield(foe, s.ability);
                    self.capture(plan, s.who)?;
                    // Only from this capture.
                    self.effects.retain(|e| e.ability != s.ability);
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
            for s in self.ours_on(foe.0, Rule::StandIn) {
                let w = s.who;
                if w != foe
                    && !self.with(w, foe)
                    && self.near(w, foe, s.reach)
                    && self.may(w, s.ability, "swap places with your carrier?")?
                {
                    self.fire(w, s.ability);
                    self.swap_places(w, foe);
                    return Ok(Reply::None);
                }
            }
            if let Some(s) = self.has(foe, Rule::SaveKeyOnCapture) {
                let near = self.allies_near(foe, s.reach);
                if let Some(ally) = self.pick(foe, s.ability, "who takes the key?", &near, true)? {
                    self.fire(foe, s.ability);
                    self.move_key(foe, ally);
                }
            }
            if let Some(s) = self.has(foe, Rule::PassOnCapture) {
                if self.may(foe, s.ability, "roll to pass the key first?")? {
                    self.fire(foe, s.ability);
                    let value = self.die()?;
                    self.offer_throw(foe, value, s.ability, None)?;
                }
            }
            if let Some(s) = self.has(foe, Rule::BreakKey).filter(|_| self.has_key(foe)) {
                if self.may(foe, s.ability, "destroy the key to stay here?")? {
                    self.fire(foe, s.ability);
                    self.lose_key(foe)?;
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
        } else {
            for s in self.ours_on(foe.0, Rule::JoinToProtect) {
                let w = s.who;
                if w != foe
                    && self.is_lone(foe)
                    && self.near(w, foe, s.reach)
                    && self.may(w, s.ability, "move next to your pawn to protect it?")?
                {
                    self.fire(w, s.ability);
                    self.jump(w, cell, false)?;
                    return Ok(Reply::Again);
                }
            }
        }
        if !key {
            if let Some(s) = self.has(foe, Rule::DonateOnCapture) {
                let mut near = self.allies_near(foe, s.reach);
                near.retain(|&a| self.can_donate(foe, a));
                if let Some(a) = self.pick(foe, s.ability, "who gets its points?", &near, false)? {
                    self.fire(foe, s.ability);
                    self.donate(foe, a, None)?;
                }
            }
            if let Some(s) = self.has(foe, Rule::PayCaptor) {
                let text = format!("pay {} points to stay here?", s.n);
                if self.points(foe) >= s.count() && self.may(foe, s.ability, &text)? {
                    self.fire(foe, s.ability);
                    self.pay(foe, s.count());
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
            if let Some(s) = self.has(foe, Rule::DuelCaptor) {
                self.fire(foe, s.ability);
                self.dueled = true;
                let (ours, theirs) = (self.die()?, self.die()?);
                if ours > theirs {
                    self.strike(who)?;
                    // It gets nowhere.
                    plan.path.clear();
                }
            }
        }
        Ok(Reply::None)
    }

    /// Sends a pawn home, or wherever its abilities say, because another one
    /// captures it, and gives the captor what it earns.
    pub(super) fn capture(&mut self, plan: &Plan, foe: Who) -> Res {
        let who = plan.who;
        let Some(cell) = self.cell(foe) else {
            return Ok(());
        };
        let (holder, pierced) = self.is_open(foe, who, cell).unwrap_or((who, None));
        // One of a barrier earns nothing either.
        let pair: Vec<Who> = self
            .on_cell(cell)
            .into_iter()
            .filter(|p| p.0 == foe.0)
            .collect();
        let split = pair.len() == 2 && self.can_split(who, &pair, cell);
        if let Some(s) = self.has(who, Rule::SplitBarrier).filter(|_| split) {
            self.fire(s.who, s.ability);
        }
        if let Some(ability) = pierced {
            self.fire(holder, ability);
        }
        self.capture_from(plan, foe, pierced.is_none() && !split)
    }

    fn capture_from(&mut self, plan: &Plan, foe: Who, pays: bool) -> Res {
        let who = plan.who;
        let Some(cell) = self.cell(foe) else {
            return Ok(());
        };
        let was = self.pawn(foe);
        let worth = if was.has_key {
            self.key_points()
        } else {
            was.points
        };
        self.now.memory.captors.insert(who.1);

        if was.has_key {
            // Abilities can save it, but not on this pawn.
            self.lose_key(foe)?;
        }

        // It stays, or goes to its start, if there is room.
        let tough = self.has(foe, Rule::Tough);
        let tough = tough.filter(|_| self.on_cell(cell).len() <= SQUARE_CAPACITY);
        let soft = self.has(foe, Rule::SoftLanding);
        let soft = soft.filter(|_| self.start_has_room(foe, 0));
        if let Some(s) = tough {
            self.fire(s.who, s.ability);
        } else if let Some(s) = soft {
            self.fire(s.who, s.ability);
            self.put(foe, Some(0), &[]);
            // As if it had just come out.
            self.pawn_mut(foe).lapped = false;
        } else {
            self.send_home(foe);
        }
        self.pawn_mut(foe).points = 0;

        self.captor_effects(who, foe, cell, worth)?;
        self.victim_effects(plan, foe, cell, &was)?;
        if pays {
            self.pay_capture(who, foe, was.has_key)?;
        }
        Ok(())
    }

    fn start_has_room(&self, who: Who, to: usize) -> bool {
        self.pawns_at(who.0, to, Some(who)).len() < SQUARE_CAPACITY
    }

    pub(super) fn progress_after_exit(&self, who: Who, cell: usize) -> usize {
        self.dist(self.start(who.0), cell)
    }

    /// What the abilities of the captor and its team do.
    fn captor_effects(&mut self, who: Who, foe: Who, cell: usize, worth: u32) -> Res {
        if let Some(s) = self.has(who, Rule::StealPoints).filter(|_| worth > 0) {
            self.fire(s.who, s.ability);
            self.gain(who, worth.min(s.count()))?;
        }
        if let Some(s) = self.has(who, Rule::CaptureDoubles) {
            let points = self.points(who);
            if points > 0 {
                self.fire(s.who, s.ability);
                self.pawn_mut(who).points = (2 * points).min(self.key_points() - 1).max(points);
            }
        }
        if let Some(s) = self.has(who, Rule::ForgeOnCapture) {
            if self.points(who) >= self.key_share(s.count()) && !self.waits_for_lap(who) {
                self.fire(s.who, s.ability);
                self.gain(who, self.key_cost(who))?;
            }
        }
        if let Some(s) = self.has(who, Rule::CaptureNext) {
            let next = self.shift(cell, 1);
            if let ([p], false) = (&self.on_cell(next)[..], self.is_safe(next)) {
                let p = *p;
                if p.0 != who.0 && !self.is_loaded(p) && !self.under(Kind::Shield, p) {
                    self.fire(s.who, s.ability);
                    self.strike(p)?;
                }
            }
        }
        if let Some(s) = self.has(who, Rule::CaptureDrains) {
            for f in self.foes(who.0) {
                if self.near_cell(f, cell, s.reach) && self.points(f) > 0 {
                    self.fire(s.who, s.ability);
                    self.pay(f, s.count());
                }
            }
        }
        if let Some(s) = self.has(who, Rule::CaptureBansBank) {
            self.fire(s.who, s.ability);
            let end = self.next_turn(foe.0);
            self.affect(Kind::NoBank, (foe.0, TEAM), s.who, s.ability, end);
        }
        if let Some(s) = self.has(who, Rule::ShieldOnCapture) {
            self.fire(s.who, s.ability);
            self.shield(who, s.ability);
        }
        if let Some(s) = self.has(who, Rule::CapturePushes) {
            let mut others = self.allies(foe);
            others.retain(|&p| self.can_hop(p, -s.n));
            let text = format!("which other pawn moves {} back?", s.n);
            if let Some(p) = self.pick(foe, s.ability, &text, &others, false)? {
                self.fire(s.who, s.ability);
                self.hop(s.who, p, -s.n, false)?;
            }
        }
        if let Some(s) = self.has(who, Rule::TakeAbility) {
            let mut kit = self.kit(foe).to_vec();
            kit.retain(|&ability| !self.abilities.is_lent(foe, ability));
            if let Some(&ability) = kit.first() {
                let text = format!("copy {}?", ability.name());
                if self.may(who, s.ability, &text)? {
                    self.fire(who, s.ability);
                    self.abilities.set_kit(who, kit);
                }
            }
        }
        for s in self.ours_on(who.0, Rule::MoveOnCapture) {
            if s.who != who {
                self.offer(s.by(), s.who, s.n)?;
            }
        }
        Ok(())
    }

    /// What the abilities of the captured pawn and its team do.
    fn victim_effects(&mut self, plan: &Plan, foe: Who, cell: usize, was: &Pawn) -> Res {
        let who = plan.who;
        if let Some(s) = self
            .own(foe, Rule::ExitWhereLost)
            .filter(|_| self.at_home(foe))
        {
            self.set(foe, s.ability, cell as i64 + 1);
        }
        for s in self.ours(foe.0, Rule::ReturnCaptured) {
            if s.who != foe
                && self.at_home(foe)
                && self.on_cell(cell).len() < SQUARE_CAPACITY
                && self.may(s.who, s.ability, "put it back on its square?")?
            {
                self.fire(s.who, s.ability);
                self.put(foe, was.progress, &[]);
                let pawn = self.pawn_mut(foe);
                (pawn.lapped, pawn.behind) = (was.lapped, was.behind);
            }
        }
        for s in self.ours_on(foe.0, Rule::SalvagePoints) {
            if s.who != foe && was.points > 0 && self.near_cell(s.who, cell, s.reach) {
                self.fire(s.who, s.ability);
                self.gain(s.who, was.points.min(s.count()))?;
            }
        }
        if let Some(s) = self.own(foe, Rule::DrainCaptor) {
            let points = self.points(who);
            if points > 0 {
                self.fire(foe, s.ability);
                self.pay(who, points);
            }
        }
        if let Some(s) = self.own(foe, Rule::MuteCaptor) {
            self.fire(foe, s.ability);
            self.affect(Kind::Mute, who, foe, s.ability, End::Never);
        }
        if let Some(s) = self.own(foe, Rule::ReturnCaptor) {
            if self.cell(who).is_some() {
                self.fire(foe, s.ability);
                self.jump_to(who, plan.from, false)?;
            }
        }
        if let Some(s) = self.own(foe, Rule::MoveOnLoss) {
            self.fire(foe, s.ability);
            self.offer_any(s.by(), s.n, true)?;
        }
        if let Some(s) = self.own(foe, Rule::Retribution) {
            self.fire(foe, s.ability);
            let points = self.points(who);
            if self.cell(who).is_some() {
                self.strike(who)?;
                if self.at_home(who) {
                    self.pawn_mut(who).points = points;
                }
            }
        }
        for s in self.ours(foe.0, Rule::Avenger) {
            let w = s.who;
            let near = was.has_key && w != foe && self.near_cell(w, cell, s.reach);
            if let (true, Some(at)) = (near, self.cell(who)) {
                if self.may(w, s.ability, "capture that pawn at once?")? {
                    self.fire(w, s.ability);
                    self.strike(who)?;
                    self.jump(w, at, false)?;
                }
            }
        }
        Ok(())
    }

    /// The bonus of a capture.
    fn pay_capture(&mut self, who: Who, foe: Who, key: bool) -> Res {
        let mut n = CAPTURE_BONUS;
        // More: the best one.
        let nemesis = self
            .own(who, Rule::NemesisBonus)
            .filter(|s| self.var(who, s.ability) == self.code(foe));
        let prey = self.own(foe, Rule::PreyBonus).filter(|_| key);
        for s in nemesis.into_iter().chain(prey) {
            self.fire(s.who, s.ability);
            n = n.max(s.count());
        }
        if let Some(s) = self.own(who, Rule::GambleBonus) {
            self.fire(who, s.ability);
            if self.die()? < 4 {
                return Ok(());
            }
            n = n.max(s.count());
        }
        let mut bonus = Bonus {
            n,
            earner: who.1,
            capture: true,
            own: false,
        };
        for s in self.ours(foe.0, Rule::PickBonusUser) {
            let mut pawns: Vec<Who> = self.of(who.0).collect();
            pawns.retain(|&p| self.can_hop(p, i64::from(n)));
            let text = "which foe uses the bonus?";
            if let Some(p) = self.pick(s.who, s.ability, text, &pawns, false)? {
                self.fire(s.who, s.ability);
                (bonus.earner, bonus.own) = (p.1, true);
            }
        }
        self.award(who.0, bonus)
    }

    /// Gives a team a bonus.
    pub(super) fn award(&mut self, player: usize, mut bonus: Bonus) -> Res {
        for s in self.ours(player, Rule::BonusDie) {
            self.fire(s.who, s.ability);
            bonus.n += self.die()?;
        }
        let earner = (player, bonus.earner);
        for s in self.theirs_on(player, Rule::SkimBonus) {
            if self.near(s.who, earner, s.reach) {
                self.fire(s.who, s.ability);
                bonus.n = bonus.n.saturating_sub(s.count());
                self.offer(s.by(), s.who, s.n)?;
            }
        }
        for s in self.ours(player, Rule::DoubleBonus) {
            if self.may(
                s.who,
                s.ability,
                &format!("double the bonus of {}?", bonus.n),
            )? {
                self.fire(s.who, s.ability);
                bonus.n *= 2;
            }
        }
        let banks = self.has(earner, Rule::BankBonus);
        let can = bonus.capture && !self.team_key(player);
        if let Some(s) = banks.filter(|_| can) {
            let most = s.count().min(bonus.n);
            let numbers: Vec<u32> = (0..=most).rev().collect();
            let n =
                self.pick_number(earner, s.ability, "how many of them are points?", &numbers)?;
            if n > 0 {
                self.fire(earner, s.ability);
                bonus.n -= n;
                self.gain(earner, n)?;
            }
        }
        if bonus.n == 0 {
            return Ok(());
        }
        if player == self.turn {
            let splits = self.own(earner, Rule::SplitBonus);
            if let Some(s) = splits.filter(|_| bonus.capture && bonus.n > 1) {
                let numbers: Vec<u32> = (0..bonus.n).collect();
                let text = "how long is the first move (0 for a single one)?";
                let n = self.pick_number(earner, s.ability, text, &numbers)?;
                if n > 0 {
                    self.fire(earner, s.ability);
                    bonus.n -= n;
                    self.now.bonuses.push(bonus);
                    bonus.n = n;
                }
            }
            self.now.bonuses.push(bonus);
            return Ok(());
        }
        // Out of its turn, it is used at once.
        let mut pawns: Vec<Who> = self.of(player).collect();
        pawns.retain(|&p| {
            self.can_hop(p, i64::from(bonus.n)) && (!bonus.own || p.1 == bonus.earner)
        });
        let text = format!("who moves the extra {}?", bonus.n);
        if let Some(p) = self.pick((player, 0), None, &text, &pawns, true)? {
            self.hop(p, p, i64::from(bonus.n), true)?;
        }
        Ok(())
    }

    // The least that abilities do to a pawn.

    /// Nobody captures a pawn until its next turn.
    pub(super) fn shield(&mut self, who: Who, ability: AbilityRef) {
        self.affect(Kind::Shield, who, who, ability, End::Start(who.0));
    }

    /// A pawn does not move on its next turn.
    pub(super) fn stun(&mut self, by: Who, ability: AbilityRef, target: Who) {
        self.fire(by, ability);
        let end = self.next_turn(target.0);
        self.affect(Kind::NoMove, target, by, ability, end);
    }

    /// Sends a foe home with an ability. It is not a capture: it earns nothing.
    /// true if it went.
    pub(super) fn strike(&mut self, target: Who) -> Res<bool> {
        if self.cell(target).is_none() {
            return Ok(false);
        }
        if self.has_key(target) {
            self.lose_key(target)?;
        }
        self.send_home(target);
        Ok(true)
    }

    /// Puts a pawn at home, with nothing.
    pub(super) fn send_home(&mut self, who: Who) {
        self.put(who, None, &[]);
        self.effects
            .retain(|e| e.who != who || e.kind == Kind::Mute);
        // A pen pal has to be marked again.
        let code = self.code(who);
        self.abilities.forget(Rule::PenPal, code);
    }

    /// Takes points a pawn spends.
    pub(super) fn pay(&mut self, who: Who, n: u32) {
        let pawn = self.pawn_mut(who);
        pawn.points = pawn.points.saturating_sub(n);
    }

    /// Leaves a marker on a square.
    pub(super) fn mark(&mut self, by: Who, ability: AbilityRef, cell: usize, until: Option<usize>) {
        self.tokens.push(Token {
            ability,
            by,
            cell,
            until,
        });
    }
}
