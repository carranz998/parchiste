//! Capturing: who can be, what they can do about it and what comes of it.

use super::moves::Plan;
use super::*;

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

    /// Whether a pawn on a square can be captured there by an attacker, and if
    /// so, the ability that makes it possible, which gives no bonus, or 0, and
    /// whose it is.
    pub(super) fn is_open(&self, foe: Who, who: Who, cell: usize) -> Option<(Who, u16)> {
        let plain = Some((who, 0));
        let safe = self.is_safe(cell) || self.team_marker(foe.0, cell, Marker::TeamSafe).is_some();
        if self.has_key(foe) && !(safe && self.has(foe, Rule::SafeWithKey).is_some()) {
            return plain;
        }
        if !safe {
            return plain;
        }
        let exposed = self
            .theirs_on(foe.0, Rule::ExposeFoes)
            .find(|s| self.near_cell(s.who, cell, s.reach));
        // The foe has lost the square's protection.
        let lost = self.under(Kind::Marked, foe)
            && self.effects.iter().any(|e| {
                e.kind == Kind::Marked
                    && e.who == foe
                    && (e.by == who
                        // A grudge is nobody else's.
                        || (catalog::change(e.ability, Rule::Grudge).is_none()
                            && e.by.0 == who.0))
            });
        if lost {
            return plain;
        }
        exposed
            .or_else(|| self.has(who, Rule::CaptureOnSafe))
            .map(Source::by)
    }

    /// true if an ability or an effect makes a capture impossible.
    pub(super) fn is_shielded(&self, foe: Who, plan: &Plan) -> bool {
        if self.cell(foe).is_none() || self.under(Kind::Shield, foe) {
            return true;
        }
        let steps = plan.path.len() as i64;
        // Its own abilities.
        let slow = |s: Source| steps <= s.n;
        let low = |s: Source| i64::from(plan.roll) < s.n;
        if self.has(foe, Rule::Guard).is_some()
            || self.has(foe, Rule::GuardFromSteps).is_some_and(slow)
            || self.has(foe, Rule::GuardFromRolls).is_some_and(low)
        {
            return true;
        }
        // Its allies'.
        !self.has_key(foe)
            && (self
                .ours_on(foe.0, Rule::GuardBeside)
                .any(|s| slow(s) && self.next_to(s.who, foe))
                || self
                    .ours_on(foe.0, Rule::GuardBehind)
                    .any(|s| self.ahead(foe, s.who) == Some(1))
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
        if key {
            for s in self.ours_on(foe.0, Rule::Bodyguard) {
                if self.with(s.who, foe) {
                    self.fire(s.who, s.id);
                    self.shield(foe, s.id);
                    self.capture(plan, s.who)?;
                    // Only from this capture.
                    self.effects.retain(|e| e.ability != s.id);
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
            if let Some(s) = self.has(foe, Rule::SaveKeyOnCapture) {
                let near = self.allies_near(foe, s.reach);
                if let Some(ally) = self.pick(foe, s.id, "who takes the key?", &near, true)? {
                    self.fire(foe, s.id);
                    self.move_key(foe, ally)?;
                }
            }
        } else {
            for s in self.ours_on(foe.0, Rule::JoinToProtect) {
                let w = s.who;
                if w != foe
                    && self.is_lone(foe)
                    && self.near(w, foe, s.reach)
                    && self.may(w, s.id, "move next to your pawn to protect it?")?
                {
                    self.fire(w, s.id);
                    self.jump(w, cell, false)?;
                    return Ok(Reply::Again);
                }
            }
        }
        if let Some(s) = self.has(foe, Rule::Dodge) {
            if self.can_hop(foe, s.n) && self.may(foe, s.id, "dodge to the next square?")? {
                self.fire(foe, s.id);
                self.hop(s.by(), foe, s.n, false)?;
                return Ok(Reply::None);
            }
        }
        if !key {
            for s in self.all_own(foe, Rule::DuelCaptor) {
                if s.reach > 0 && !self.is_alone_but(foe, who, s.reach) {
                    continue;
                }
                self.fire(foe, s.id);
                self.dueled = true;
                let (ours, theirs) = (self.die()?, self.die()?);
                if ours + s.count() > theirs {
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
        }
        Ok(Reply::None)
    }

    /// true if a pawn has no other within some steps but its captor.
    fn is_alone_but(&self, foe: Who, who: Who, reach: usize) -> bool {
        self.all_pawns()
            .all(|p| p == foe || p == who || !self.near(foe, p, reach))
    }

    /// Sends a pawn home, or wherever its abilities say, because another one
    /// captures it, and gives the captor what it earns.
    pub(super) fn capture(&mut self, plan: &Plan, foe: Who) -> Res {
        let who = plan.who;
        let Some(cell) = self.cell(foe) else {
            return Ok(());
        };
        let (holder, pierced) = self.is_open(foe, who, cell).unwrap_or((who, 0));
        self.effects
            .retain(|e| !(e.who == foe && e.kind == Kind::Marked));
        self.fire(holder, pierced);
        // Some ways to capture earn nothing.
        let pays = pierced == 0 && catalog::change(plan.by, Rule::TuneCapture).is_none();
        self.capture_from(who, foe, pays)
    }

    fn capture_from(&mut self, who: Who, foe: Who, pays: bool) -> Res {
        let Some(cell) = self.cell(foe) else {
            return Ok(());
        };
        let was = self.pawn(foe);
        let worth = if was.has_key { KEY_POINTS } else { was.points };
        self.memory.captors.insert(who.1);
        let lost = if was.has_key {
            " and destroyed its key"
        } else {
            ""
        };
        self.news.push(format!(
            "captured pawn {} of player {}{lost}",
            self.name(foe),
            foe.0 + 1
        ));

        if was.has_key {
            // Abilities can save it, but not on this pawn.
            self.lose_key(foe)?;
        }

        let soft = self.has(foe, Rule::SoftLanding);
        if let Some(s) = soft {
            self.fire(foe, s.id);
        }
        let home = !(soft.is_some() && self.start_has_room(foe, 0));
        if home {
            self.send_home(foe);
        } else {
            self.put(foe, Some(0), &[]);
            // As if it had just come out.
            self.pawn_mut(foe).lapped = false;
        }
        self.pawn_mut(foe).points = 0;

        self.captor_effects(who, worth)?;
        self.victim_effects(who, foe, cell, &was, home)?;
        if pays {
            self.pay_capture(who, foe)?;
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
    fn captor_effects(&mut self, who: Who, worth: u32) -> Res {
        if let Some(s) = self.has(who, Rule::StealPoints).filter(|_| worth > 0) {
            self.fire(who, s.id);
            self.gain(who, worth.min(s.count()))?;
        }
        for s in self.ours_on(who.0, Rule::MoveOnCapture) {
            if s.who != who {
                self.offer(s.by(), s.who, s.n)?;
            }
        }
        Ok(())
    }

    /// What the abilities of the captured pawn and its team do.
    fn victim_effects(&mut self, who: Who, foe: Who, cell: usize, was: &Pawn, home: bool) -> Res {
        // The pawn's own work though it is at home now.
        for s in self.ours(foe.0, Rule::BankAfterLoss) {
            self.set(s.who, s.id, 1);
        }
        if let Some(s) = self.own(foe, Rule::Grudge) {
            self.fire(foe, s.id);
            self.effects.retain(|e| e.ability != s.id || e.by != foe);
            self.affect(Kind::Marked, who, foe, s.id, End::Never);
        }
        if let Some(s) = self.own(foe, Rule::StunCaptor) {
            self.stun(foe, s.id, who);
        }
        for s in self.ours(foe.0, Rule::FreeCaptured) {
            if s.who != foe && home {
                self.fire(s.who, s.id);
                let end = self.next_turn(foe.0);
                self.affect(Kind::AnyExit, foe, s.who, s.id, end);
            }
        }
        if let Some(s) = self.own(foe, Rule::Retribution) {
            self.fire(foe, s.id);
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
                if self.may(w, s.id, "capture that pawn at once?")? {
                    self.fire(w, s.id);
                    self.strike(who)?;
                    self.jump(w, at, false)?;
                }
            }
        }
        Ok(())
    }

    /// The bonus of a capture.
    fn pay_capture(&mut self, who: Who, foe: Who) -> Res {
        let mut n = CAPTURE_BONUS;
        // More, by the captor: the best one.
        let nemesis = self
            .own(who, Rule::NemesisBonus)
            .filter(|s| self.var(who, s.id) == self.code(foe));
        for s in nemesis.into_iter().chain(self.own(who, Rule::CaptureBonus)) {
            self.fire(who, s.id);
            n = n.max(s.count());
        }
        // Less, by the captured team.
        for s in self.den(Rule::FoeCaptureBonus) {
            if s.who.0 == foe.0 && self.at_home(foe) {
                self.fire(s.who, s.id);
                n = n.min(s.count());
            }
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
            if let Some(p) = self.pick(s.who, s.id, text, &pawns, false)? {
                self.fire(s.who, s.id);
                (bonus.earner, bonus.own) = (p.1, true);
            }
        }
        self.award(who.0, bonus)
    }

    /// Gives a team a bonus.
    pub(super) fn award(&mut self, player: usize, mut bonus: Bonus) -> Res {
        for s in self.ours(player, Rule::BonusDie) {
            self.fire(s.who, s.id);
            bonus.n += self.die()?;
        }
        for s in self.ours_on(player, Rule::BonusPoints) {
            self.fire(s.who, s.id);
            self.gain(s.who, s.count())?;
        }
        if bonus.n == 0 {
            return Ok(());
        }
        if player == self.turn {
            self.bonuses.push(bonus);
            return Ok(());
        }
        // Out of its turn, it is used at once.
        let mut pawns: Vec<Who> = self.of(player).collect();
        pawns.retain(|&p| {
            self.can_hop(p, i64::from(bonus.n)) && (!bonus.own || p.1 == bonus.earner)
        });
        let text = format!("who moves the extra {}?", bonus.n);
        if let Some(p) = self.pick((player, 0), 0, &text, &pawns, true)? {
            self.hop((p, 0), p, i64::from(bonus.n), true)?;
        }
        Ok(())
    }

    // The least that abilities do to a pawn.

    /// Nobody captures a pawn until its next turn.
    pub(super) fn shield(&mut self, who: Who, ability: u16) {
        self.affect(Kind::Shield, who, who, ability, End::Start(who.0));
    }

    /// A pawn does not move on its next turn.
    pub(super) fn stun(&mut self, by: Who, id: u16, target: Who) {
        self.fire(by, id);
        let end = self.next_turn(target.0);
        self.affect(Kind::NoMove, target, by, id, end);
    }

    /// Sends a foe home with an ability. It is not a capture: it earns nothing.
    /// true if it went.
    pub(super) fn strike(&mut self, target: Who) -> Res<bool> {
        if self.cell(target).is_none() {
            return Ok(false);
        }
        self.news.push(format!(
            "sent pawn {} of player {} home",
            self.name(target),
            target.0 + 1
        ));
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
            .retain(|e| e.who != who || matches!(e.kind, Kind::Mute | Kind::AnyExit));
        self.spent
            .retain(|&(w, _), limit| w != who || *limit != Limit::Home);
        // A pen pal has to be marked again.
        let code = self.code(who);
        self.vars
            .retain(|&(_, id), n| catalog::change(id, Rule::PenPal).is_none() || *n != code);
    }

    /// Takes points a pawn spends.
    pub(super) fn pay(&mut self, who: Who, n: u32) {
        let pawn = self.pawn_mut(who);
        pawn.points = pawn.points.saturating_sub(n);
    }

    /// Leaves a marker on a square.
    pub(super) fn mark(
        &mut self,
        by: Who,
        ability: u16,
        cell: usize,
        n: u32,
        until: Option<usize>,
    ) {
        self.tokens.push(Token {
            ability,
            by,
            cell,
            n,
            until,
        });
    }
}
