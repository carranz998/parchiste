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
    /// so, the ability that makes it possible, which gives no bonus, or 0.
    pub(super) fn is_open(&self, foe: Who, who: Who, cell: usize) -> Option<u16> {
        let key = self.has_key(foe);
        let homestead = self
            .tokens
            .iter()
            .any(|t| t.ability == 966 && t.cell == cell && t.by.0 == foe.0);
        let safe = self.is_safe(cell) || homestead;
        if key {
            let kept = self.has(foe, 454);
            if !(safe && kept) {
                return Some(0);
            }
        }
        if !safe {
            return Some(0);
        }
        let exposed = self
            .on(310)
            .iter()
            .any(|&w| w.0 != foe.0 && self.near_cell(w, cell, 1));
        // The foe has lost the square's protection.
        let lost = self.under(Kind::Marked, foe)
            && self.effects.iter().any(|e| {
                e.kind == Kind::Marked
                    && e.who == foe
                    && (e.by == who || (e.ability != 246 && e.by.0 == who.0))
            });
        if lost {
            return Some(0);
        }
        if exposed {
            return Some(310);
        }
        self.has(who, 296).then_some(296)
    }

    /// true if an ability or an effect makes a capture impossible.
    pub(super) fn is_shielded(&self, foe: Who, plan: &Plan) -> bool {
        let Some(cell) = self.cell(foe) else {
            return true;
        };
        let key = self.has_key(foe);
        let points = self.points(foe);
        let steps = plan.path.len();
        let beside = |id: u16| {
            self.on(id)
                .iter()
                .any(|&w| w.0 == foe.0 && self.next_to(w, foe))
        };
        let has = |id| self.has(foe, id);
        if self.under(Kind::Shield, foe) {
            return true;
        }
        let ally_beside = self.allies(foe).iter().any(|&a| self.next_to(a, foe));
        let sides = |reach: usize| {
            let side = |ahead: bool| {
                self.allies(foe).iter().any(|&a| {
                    let steps = if ahead {
                        self.ahead(foe, a)
                    } else {
                        self.ahead(a, foe)
                    };
                    steps.is_some_and(|d| d > 0 && d <= reach)
                })
            };
            side(true) && side(false)
        };
        let behind_barrier = self
            .barrier_on(self.shift(cell, 1))
            .is_some_and(|b| b[0].0 == foe.0);
        // Its own abilities.
        let own = [
            (478, key && plan.roll < 5),
            (742, points > 0 && steps <= 3),
            (834, !key && ally_beside && steps <= 2),
            (841, !key && sides(3)),
            (888, !key && behind_barrier),
            (923, !key && self.in_line(foe)),
        ];
        if own.iter().any(|&(id, when)| when && has(id)) {
            return true;
        }
        // Its allies'.
        !key && ((steps <= 2 && beside(834))
            || self
                .on(840)
                .iter()
                .any(|&w| w.0 == foe.0 && self.ahead(foe, w) == Some(1))
            || self.on(923).iter().any(|&w| {
                w.0 == foe.0 && self.in_line(w) && self.in_line(foe) && self.near(w, foe, 2)
            }))
    }

    /// Asks a pawn about to be captured, and its team, what they do.
    pub(super) fn reply(&mut self, plan: &mut Plan, foe: Who) -> Res<Reply> {
        let who = plan.who;
        let Some(cell) = self.cell(foe) else {
            return Ok(Reply::None);
        };
        let key = self.has_key(foe);
        let team = |game: &Self, id: u16| {
            let mut pawns = game.on(id);
            pawns.retain(|w| w.0 == foe.0);
            pawns
        };
        if key {
            for w in team(self, 456) {
                if self.with(w, foe) {
                    self.fire(w, 456);
                    self.shield(foe, 456);
                    self.capture(plan, w)?;
                    // Only from this capture.
                    self.effects.retain(|e| e.ability != 456);
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
            if self.has(foe, 490) {
                let near = self.allies_near(foe, 2);
                if let Some(ally) = self.pick(foe, 490, "who takes the key?", &near, true)? {
                    self.fire(foe, 490);
                    self.move_key(foe, ally)?;
                }
            }
        } else {
            for w in team(self, 157) {
                if w != foe
                    && self.is_lone(foe)
                    && !self.has_key(w)
                    && self.near(w, foe, 2)
                    && self.may(w, 157, "move next to your pawn to protect it?")?
                {
                    self.fire(w, 157);
                    self.jump(w, cell, false)?;
                    return Ok(Reply::Again);
                }
            }
        }
        if self.has(foe, 257)
            && self.can_hop(foe, 1)
            && self.may(foe, 257, "dodge to the next square?")?
        {
            self.fire(foe, 257);
            self.hop((foe, 257), foe, 1, false)?;
            return Ok(Reply::None);
        }
        for (id, when) in [(240, !key), (830, !key && self.is_alone_but(foe, who))] {
            if when && self.has(foe, id) {
                self.fire(foe, id);
                self.dueled = true;
                let (ours, theirs) = (self.die()?, self.die()?);
                let held = if id == 830 {
                    ours >= theirs
                } else {
                    ours > theirs
                };
                if held {
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
        }
        Ok(Reply::None)
    }

    fn is_alone_but(&self, foe: Who, who: Who) -> bool {
        self.all_pawns()
            .all(|p| p == foe || p == who || !self.near(foe, p, 3))
    }

    /// Sends a pawn home, or wherever its abilities say, because another one
    /// captures it, and gives the captor what it earns.
    pub(super) fn capture(&mut self, plan: &Plan, foe: Who) -> Res {
        let who = plan.who;
        let Some(cell) = self.cell(foe) else {
            return Ok(());
        };
        let pierced = self.is_open(foe, who, cell).unwrap_or(0);
        self.effects
            .retain(|e| !(e.who == foe && e.kind == Kind::Marked));
        if pierced != 0 {
            let holder = if pierced == 310 {
                let mut near = self.on(310);
                near.retain(|&w| w.0 != foe.0 && self.near_cell(w, cell, 1));
                near.first().copied().unwrap_or(who)
            } else {
                who
            };
            self.fire(holder, pierced);
        }
        // Some ways to capture earn nothing.
        let pays = pierced == 0 && plan.by != 188;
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

        let soft = self.has(foe, 241);
        if soft {
            self.fire(foe, 241);
        }
        let home = !(soft && self.start_has_room(foe, 0));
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
        if self.has(who, 171) && worth > 0 && !self.team_key(who.0) {
            self.fire(who, 171);
            self.gain(who, worth.min(5))?;
        }
        for w in self.on(193) {
            if w.0 == who.0 && w != who {
                self.offer((w, 193), w, 5)?;
            }
        }
        Ok(())
    }

    /// What the abilities of the captured pawn and its team do.
    fn victim_effects(&mut self, who: Who, foe: Who, cell: usize, was: &Pawn, home: bool) -> Res {
        // The pawn's own work though it is at home now.
        let own = |game: &Self, id: u16| game.own(foe, id);
        let team = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == foe.0);
            pawns
        };
        for w in team(self, 369) {
            self.set(w, 369, 1);
        }
        if own(self, 246) {
            self.fire(foe, 246);
            self.effects.retain(|e| e.ability != 246 || e.by != foe);
            self.affect(Kind::Marked, who, foe, 246, End::Never);
        }
        if own(self, 247) {
            self.stun(foe, 247, who);
        }
        for w in team(self, 33) {
            if w != foe && home {
                self.fire(w, 33);
                let end = self.next_turn(foe.0);
                self.affect(Kind::AnyExit, foe, w, 33, end);
            }
        }
        if own(self, 245) {
            self.fire(foe, 245);
            let points = self.points(who);
            if self.cell(who).is_some() {
                self.strike(who)?;
                if self.at_home(who) {
                    self.pawn_mut(who).points = points;
                }
            }
        }
        for w in team(self, 477) {
            let at = self.cell(who);
            if let (true, Some(at)) = (was.has_key && w != foe && self.near_cell(w, cell, 6), at) {
                if self.may(w, 477, "capture that pawn at once?")? {
                    self.fire(w, 477);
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
        let team = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == foe.0);
            pawns
        };
        // More, by the captor: the best one.
        for (id, when, worth) in [
            (214, self.var(who, 214) == self.code(foe), 40),
            (
                847,
                self.foes(who.0).iter().any(|&f| self.next_to(f, who)),
                25,
            ),
        ] {
            if when && self.own(who, id) {
                self.fire(who, id);
                n = n.max(worth);
            }
        }
        // Less, by the captured team.
        for w in self.den(256) {
            if w.0 == foe.0 && self.at_home(foe) {
                self.fire(w, 256);
                n = n.min(10);
            }
        }
        let mut bonus = Bonus {
            n,
            earner: who.1,
            capture: true,
            own: false,
        };
        for w in team(self, 230) {
            let mut pawns: Vec<Who> = self.of(who.0).collect();
            pawns.retain(|&p| self.can_hop(p, i64::from(n)));
            if let Some(p) = self.pick(w, 230, "which foe uses the bonus?", &pawns, false)? {
                self.fire(w, 230);
                (bonus.earner, bonus.own) = (p.1, true);
            }
        }
        self.award(who.0, bonus)
    }

    /// Gives a team a bonus.
    pub(super) fn award(&mut self, player: usize, mut bonus: Bonus) -> Res {
        let team = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == player);
            pawns
        };
        for w in team(self, 222) {
            self.fire(w, 222);
            bonus.n += self.die()?;
        }
        for w in team(self, 233) {
            if self.cell(w).is_some() {
                self.fire(w, 233);
                self.gain(w, 1)?;
            }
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
        self.vars.retain(|&(_, id), n| id != 430 || *n != code);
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
