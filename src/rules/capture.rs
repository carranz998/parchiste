//! Capturing: who can be, what they can do about it and what comes of it.

use super::moves::Plan;
use super::*;

/// What a pawn about to be captured does to the capture.
pub(super) enum Reply {
    /// The move goes on, though it can end somewhere else.
    None,
    /// The move has to be another one.
    Again,
    /// The attacker goes home.
    Lost,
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
        let pocket = self.has(foe, 284)
            && !key
            && [1, -1].iter().any(|&n| self.is_safe(self.shift(cell, n)));
        let safe = self.is_safe(cell) || homestead || pocket;
        if key {
            let kept = self.has(foe, 454) || self.var(foe, 379) == 1;
            if !(safe && kept) {
                return Some(0);
            }
        }
        if !safe {
            return Some(0);
        }
        let points = self.points(foe);
        let with = |id: u16, reach: usize| {
            self.on(id)
                .iter()
                .any(|&w| w.0 != foe.0 && self.near_cell(w, cell, reach))
        };
        // The foe has lost the square's protection.
        let lost = self.under(Kind::Marked, foe)
            && self.effects.iter().any(|e| {
                e.kind == Kind::Marked
                    && e.who == foe
                    && (e.by == who || (e.ability != 246 && e.by.0 == who.0))
            });
        let blockade =
            self.has(foe, 35) && (0..self.pawns.len()).any(|p| p != foe.0 && self.start(p) == cell);
        let gatecrasher =
            self.has(foe, 639) && (0..self.pawns.len()).any(|p| p != foe.0 && self.gate(p) == cell);
        let ready = self.var(foe, 380) == 1;
        let bare = lost || blockade || gatecrasher || ready;
        if !self.is_proof(foe) && (bare || with(289, 0) || (self.is_loaded(foe) && with(801, 1))) {
            return Some(0);
        }
        let has = |id| self.has(who, id);
        if (has(468) && self.has_key(who)) || (has(659) && self.gate(who.0) == cell) {
            return Some(0);
        }
        if !self.is_proof(foe) && with(310, 1) {
            return Some(310);
        }
        [
            (282, points > 0),
            (296, true),
            (312, self.is_leading(foe.0)),
            (757, !self.is_loaded(who) && !self.is_loaded(foe)),
            (851, self.is_first(who)),
        ]
        .into_iter()
        .find_map(|(id, when)| (when && has(id)).then_some(id))
    }

    /// true if an ability or an effect makes a capture impossible.
    pub(super) fn is_shielded(&self, foe: Who, plan: &Plan) -> bool {
        let who = plan.who;
        let Some(cell) = self.cell(foe) else {
            return true;
        };
        // No ability stops it.
        if self.has(who, 998) {
            return false;
        }
        let key = self.has_key(foe);
        let points = self.points(foe);
        let loaded = key || points > 0;
        let steps = plan.path.len();
        let near = |id: u16, reach: usize| {
            self.on(id)
                .iter()
                .any(|&w| w.0 == foe.0 && w != foe && self.near(w, foe, reach))
        };
        let beside = |id: u16| {
            self.on(id)
                .iter()
                .any(|&w| w.0 == foe.0 && self.next_to(w, foe))
        };
        let has = |id| self.has(foe, id);
        // Who never captures.
        if self.has(who, 218) && self.var(who, 218) != foe.0 as i64 + 1 {
            return true;
        }
        if self.round() == 0 && !self.any(974).is_empty() {
            return true;
        }
        if self.under(Kind::Shield, foe) || self.var(foe, 9) > 0 {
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
        let behind_barrier = |id: u16, own: bool| {
            self.barrier_on(self.shift(cell, 1)).is_some_and(|b| {
                b[0].0 == foe.0
                    && (if own {
                        has(id)
                    } else {
                        b.iter().any(|&p| self.has(p, id))
                    })
            })
        };
        let gate = self.gate(foe.0) == cell;
        let start = self.start(foe.0) == cell;
        let hall = |id: u16| self.hall(id).iter().any(|w| w.0 == foe.0);
        let carrier = self.carrier_of(foe.0);
        // Its own abilities.
        let own = [
            (65, !loaded),
            (89, plan.roll == AGAIN_ROLL),
            (258, plan.bonus),
            (264, points == 0 && ally_beside),
            (274, self.homes(who.0) >= 2),
            (276, !self.team_key(foe.0) && self.has_key(who)),
            (
                413,
                carrier.is_some_and(|c| c != foe && self.near(c, foe, 2)),
            ),
            (458, key && steps > 6),
            (460, key && self.is_loaded(who)),
            (478, key && plan.roll < 5),
            (
                663,
                gate && self.var(foe, 663) >= i64::from(self.turns[foe.0]),
            ),
            (742, points > 0 && steps <= 3),
            (763, !loaded && self.is_loaded(who)),
            (819, points >= 13 && plan.bonus),
            (834, !key && ally_beside && steps <= 2),
            (838, !key && sides(1)),
            (841, !key && sides(3)),
            (860, self.start(who.0) == cell),
            (878, plan.bonus && self.in_formation(foe)),
            (
                887,
                steps <= 3 && self.homebodies(foe.0).len() == self.pawn_count() - 1,
            ),
            (888, !key && behind_barrier(888, true)),
            (923, !key && self.in_line(foe)),
            (961, self.round() < 2),
        ];
        if own.iter().any(|&(id, when)| when && has(id)) {
            return true;
        }
        // Its allies'.
        (!key
            && ((self.on_safe_near(foe, 285))
                || (loaded && beside(791))
                || (steps <= 2 && beside(834))
                || self
                    .on(840)
                    .iter()
                    .any(|&w| w.0 == foe.0 && self.ahead(foe, w) == Some(1))
                || (gate && hall(733))
                || behind_barrier(335, false)
                || self.on(923).iter().any(|&w| {
                    w.0 == foe.0 && self.in_line(w) && self.in_line(foe) && self.near(w, foe, 2)
                })))
            || (plan.bonus && near(917, 3))
            || (plan.bonus
                && self.in_formation(foe)
                && self
                    .on(878)
                    .iter()
                    .any(|&w| w.0 == foe.0 && self.in_formation(w) && self.near(w, foe, 6)))
            || (key
                && (self.on(648).iter().any(|&w| {
                    w.0 == foe.0 && self.cell(w) == Some(self.gate(foe.0)) && self.near(w, foe, 3)
                }) || (gate && self.any(655).iter().any(|w| w.0 == foe.0))
                    || ((gate || start) && self.goal(729).iter().any(|w| w.0 == foe.0))
                    || (start && near(904, 0))
                    || (!self.is_loaded(who)
                        && self
                            .on(750)
                            .iter()
                            .any(|&w| w.0 == foe.0 && self.with(w, foe) && self.points(w) > 0))))
    }

    /// true if an ally on a safe square protects the pawns next to it.
    fn on_safe_near(&self, foe: Who, id: u16) -> bool {
        self.on(id)
            .iter()
            .any(|&w| w.0 == foe.0 && self.on_safe(w) && self.next_to(w, foe))
    }

    /// Asks a pawn about to be captured, and its team, what they do.
    pub(super) fn reply(&mut self, plan: &mut Plan, foe: Who) -> Res<Reply> {
        let who = plan.who;
        if self.own(who, 998) {
            self.fire(who, 998);
            return Ok(Reply::None);
        }
        let Some(cell) = self.cell(foe) else {
            return Ok(Reply::None);
        };
        let key = self.has_key(foe);
        let team = |game: &Self, id: u16| {
            let mut pawns = game.on(id);
            pawns.retain(|w| w.0 == foe.0);
            pawns
        };
        if self.has(foe, 281) && self.may(foe, 281, "stop this capture?")? {
            self.fire(foe, 281);
            return Ok(Reply::Again);
        }
        if self.has(foe, 14) && !key {
            let start = self.start(foe.0);
            if start != cell
                && self.has_room(foe, start)
                && self.may(foe, 14, "jump back to your start?")?
            {
                self.fire(foe, 14);
                self.jump_to(foe, 0, false)?;
                return Ok(Reply::None);
            }
        }
        if key {
            if self.has(foe, 155) && self.may(foe, 155, "pass the key before it is captured?")? {
                self.fire(foe, 155);
                let value = self.die()?;
                self.offer_throw(foe, value, 155, None)?;
                if !self.has_key(foe) {
                    return Ok(Reply::None);
                }
            }
            for w in team(self, 159) {
                if w != foe
                    && self.near(w, foe, 2)
                    && self.may(w, 159, "take the place of your carrier?")?
                {
                    self.fire(w, 159);
                    self.swap_places(w, 159, w, foe)?;
                    return Ok(Reply::None);
                }
            }
            for w in team(self, 782) {
                if self.points(w) >= 4
                    && self.can_hop(foe, 1)
                    && self.may(w, 782, "pay 4 points to move your carrier 1?")?
                {
                    self.fire(w, 782);
                    self.pay(w, 4);
                    self.hop((w, 782), foe, 1, false)?;
                    return Ok(Reply::None);
                }
            }
            for w in team(self, 768) {
                if self.with(w, foe)
                    && self.points(w) >= 4
                    && self.may(w, 768, "pay 4 points to save your carrier?")?
                {
                    self.fire(w, 768);
                    self.pay(w, 4);
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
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
            if self.has(foe, 502) && self.may(foe, 502, "destroy the key to save the pawn?")? {
                self.fire(foe, 502);
                self.lose_key(foe, Some(who), plan.roll)?;
                self.shorten(plan);
                return Ok(Reply::None);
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
        if self.has(foe, 253) {
            let mut near = self.allies_near(foe, 2);
            near.retain(|&a| {
                self.cell(a)
                    .is_some_and(|c| c != cell && self.has_room(foe, c))
            });
            if let Some(ally) = self.pick(foe, 253, "move onto which ally?", &near, true)? {
                self.fire(foe, 253);
                if let Some(to) = self.cell(ally) {
                    self.jump(foe, to, false)?;
                }
                return Ok(Reply::Again);
            }
        }
        for w in team(self, 269) {
            if self.next_to(w, foe) && self.may(w, 269, "be captured instead of your pawn?")? {
                self.fire(w, 269);
                self.swap_places(w, 269, w, foe)?;
                return Ok(Reply::None);
            }
        }
        for w in team(self, 270) {
            if w != foe
                && self.near(w, foe, 6)
                && self.can_hop(foe, 3)
                && self.may(w, 270, "move your pawn 3 instead?")?
            {
                self.fire(w, 270);
                self.hop((w, 270), foe, 3, false)?;
                return Ok(Reply::None);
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
        if self.has(foe, 278) && self.can_hop(foe, 1) {
            self.fire(foe, 278);
            if self.die()? == 6 {
                self.hop((foe, 278), foe, 1, false)?;
                return Ok(Reply::None);
            }
        }
        if self.has(foe, 346)
            && !key
            && self.points(foe) >= 6
            && self.may(foe, 346, "lose 6 points to stay?")?
        {
            self.fire(foe, 346);
            self.pay(foe, 6);
            self.shorten(plan);
            return Ok(Reply::None);
        }
        for (id, when) in [
            (240, !key),
            (255, !key),
            (830, !key && self.is_alone_but(foe, who)),
            (457, key),
        ] {
            if when && self.has(foe, id) {
                self.fire(foe, id);
                self.dueled = true;
                let (ours, theirs) = (self.die()?, self.die()?);
                let held = if id == 830 {
                    ours >= theirs
                } else {
                    ours > theirs
                };
                if held && id == 255 {
                    return Ok(Reply::Lost);
                }
                if held {
                    self.shorten(plan);
                    return Ok(Reply::None);
                }
            }
        }
        if self.has(foe, 279) && !key {
            self.fire(foe, 279);
            if self.die()? >= 4 {
                self.shorten(plan);
                for _ in 0..2 {
                    if !plan.path.is_empty() {
                        self.shorten(plan);
                    }
                }
            } else {
                self.skips[foe.0] += 1;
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
        let pays = pierced == 0 && ![182, 188, 317, 805].contains(&plan.by);
        self.capture_from(who, foe, plan, pays)
    }

    fn capture_from(&mut self, who: Who, foe: Who, plan: &Plan, pays: bool) -> Res {
        let Some(cell) = self.cell(foe) else {
            return Ok(());
        };
        let was = self.pawn(foe);
        let mates = self.mates(foe);
        let near_foe = |game: &Self, id: u16, reach: usize| {
            let mut pawns = game.on(id);
            pawns.retain(|&w| w.0 == foe.0 && w != foe && game.near_cell(w, cell, reach));
            pawns
        };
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

        // The points it does not lose.
        if was.points > 0 {
            if self.has(foe, 243) {
                let near = self.allies_near(foe, 6);
                if let Some(ally) = self.pick(foe, 243, "who gets its points?", &near, true)? {
                    self.fire(foe, 243);
                    self.pawn_mut(foe).points = 0;
                    self.gain((foe, 243), ally, was.points)?;
                }
            }
            if self.has(foe, 254) && self.points(foe) > 0 {
                self.fire(foe, 254);
                let n = self.points(foe);
                self.pawn_mut(foe).points = 0;
                self.mark(foe, 254, cell, n, None);
            }
        }
        let mut kept = 0;
        let points = self.points(foe);
        if points > 0 {
            for (id, n) in [
                (242, points.min(5)),
                (405, if self.team_key(foe.0) { points } else { 0 }),
                (814, points / 5),
            ] {
                if self.has(foe, id) && n > kept {
                    self.fire(foe, id);
                    kept = n;
                }
            }
            if self.has(foe, 822) && points >= 10 {
                self.fire(foe, 822);
                if self.die()? >= 5 {
                    kept = points;
                }
            }
            for w in near_foe(self, 794, 6) {
                self.fire(w, 794);
                kept = kept.max(points.min(3));
            }
            for w in self.hall(700) {
                if w.0 == foe.0 {
                    self.fire(w, 700);
                    kept = kept.max(points.min(3));
                }
            }
            for w in near_foe(self, 348, 3) {
                self.fire(w, 348);
                self.gain((w, 348), w, (points - kept).min(5))?;
            }
        }
        // No ability undoes it.
        let last = self.has(who, 998);
        let tough = self.has(foe, 265) && !last;
        if was.has_key {
            // Abilities can save it, but not on this pawn.
            self.lose_key(foe, Some(who), plan.roll)?;
        }

        // Where it goes.
        let first_home = self.homes(foe.0) == self.pawn_count() - 1;
        let start = if last {
            None
        } else if tough {
            self.fire(foe, 265);
            self.pawn_mut(foe).points = 0;
            Some(None)
        } else if self.has(foe, 241) {
            self.fire(foe, 241);
            Some(Some(0))
        } else if self.has(foe, 275) && first_home {
            self.fire(foe, 275);
            Some(Some(0))
        } else if self.has(who, 191) {
            self.fire(who, 191);
            Some(Some(0))
        } else if self.has(foe, 259) && points == 0 && !was.has_key {
            self.fire(foe, 259);
            let safe = self.next_safe(cell, -1);
            safe.map(|c| Some(self.progress_on(foe, c)))
        } else {
            let mut call = self.den(6);
            call.retain(|w| w.0 == foe.0);
            if let Some(&w) = call.first() {
                self.fire(w, 6);
                Some(Some(0))
            } else if self.has(foe, 263) {
                let mut rich: Vec<Who> = self.of(foe.0).filter(|&p| p != foe).collect();
                rich.retain(|&p| self.points(p) >= 5);
                let payer = self.pick(foe, 263, "who pays 5 points to save it?", &rich, true)?;
                payer.map(|p| {
                    self.fire(foe, 263);
                    self.pay(p, 5);
                    Some(0)
                })
            } else {
                None
            }
        };
        let mut home = false;
        match start {
            Some(None) => {
                // With no room left on its square, it is the one behind.
                if self.on_cell(cell).len() > SQUARE_CAPACITY {
                    self.hop((foe, 265), foe, -1, false)?;
                }
                if self.on_cell(cell).len() > SQUARE_CAPACITY {
                    self.send_home(foe);
                    home = true;
                }
            }
            Some(Some(to)) if self.start_has_room(foe, to) => {
                self.pawn_mut(foe).points = kept;
                self.put(foe, Some(to), &[]);
                if to == 0 {
                    // As if it had just come out.
                    self.pawn_mut(foe).lapped = false;
                }
            }
            _ => {
                home = true;
                self.send_home(foe);
                self.pawn_mut(foe).points = kept;
            }
        }
        for w in self.any(271) {
            if w.0 == foe.0
                && home
                && !last
                && self.has_room(foe, cell)
                && self.on_cell(cell).is_empty()
                && self.may(w, 271, "return it to its square?")?
            {
                self.fire(w, 271);
                let to = self.progress_after_exit(foe, cell);
                self.put(foe, Some(to), &[]);
                home = false;
            }
        }

        self.captor_effects(who, foe, plan, cell, worth, home, &mates)?;
        self.victim_effects(who, foe, plan, cell, &was, home)?;
        self.witness_effects(who, foe, plan, cell)?;
        if pays {
            self.pay_capture(who, foe, &was, cell)?;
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
    #[allow(clippy::too_many_arguments)]
    fn captor_effects(
        &mut self,
        who: Who,
        foe: Who,
        plan: &Plan,
        cell: usize,
        worth: u32,
        home: bool,
        mates: &[Who],
    ) -> Res {
        let on = self.cell(who).is_some();
        let has = |game: &Self, id: u16| on && game.has(who, id);
        if has(self, 171) && worth > 0 && !self.team_key(who.0) {
            self.fire(who, 171);
            self.gain((who, 171), who, worth.min(5))?;
        }
        if has(self, 172) && worth == KEY_POINTS {
            self.fire(who, 172);
            let end = self.next_turn(foe.0);
            self.affect(Kind::NoBank, (foe.0, TEAM), who, 172, end);
        }
        if has(self, 186) {
            self.fire(who, 186);
            let end = self.next_turn(foe.0);
            self.affect(Kind::NoBank, (foe.0, TEAM), who, 186, end);
        }
        if has(self, 175) && home {
            self.fire(who, 175);
            let end = self.next_turn(foe.0);
            self.affect(Kind::NoExit, foe, who, 175, end);
        }
        if has(self, 185) && home {
            self.fire(who, 185);
            self.set(foe, 185, 1);
        }
        if has(self, 176) {
            let ahead = self.on_cell(self.shift(cell, 1));
            if let [next] = ahead[..] {
                if next.0 != who.0 && !self.is_loaded(next) {
                    self.fire(who, 176);
                    self.strike(who, 176, next)?;
                }
            }
        }
        if has(self, 179) && worth == KEY_POINTS {
            if let Some(&mate) = mates.first().filter(|&&m| self.cell(m) == Some(cell)) {
                self.fire(who, 179);
                self.strike(who, 179, mate)?;
            }
        }
        if has(self, 181) {
            for f in self.foes(who.0) {
                if self.near_cell(f, cell, 3) && self.points(f) > 0 {
                    self.fire(who, 181);
                    self.lose((who, 181), f, 2)?;
                }
            }
        }
        if has(self, 189) {
            for f in self.of(foe.0) {
                if self.points(f) > 0 {
                    self.fire(who, 189);
                    self.lose((who, 189), f, 1)?;
                }
            }
        }
        if has(self, 187) && !self.has_key(who) {
            self.fire(who, 187);
            self.shield(who, 187);
        }
        if has(self, 192) && self.may(who, 192, "make them miss a turn?")? {
            self.fire(who, 192);
            self.skips[foe.0] += 1;
        }
        if has(self, 195) {
            let mut others = self.team_on(foe.0);
            others.retain(|&p| p != foe);
            if let Some(p) = self.pick(foe, 0, "which pawn moves 5 back?", &others, false)? {
                self.fire(who, 195);
                self.hop((who, 195), p, -5, false)?;
            }
        }
        if has(self, 347) && self.points(who) > 0 {
            self.fire(who, 347);
            let n = self
                .points(who)
                .min(KEY_POINTS - 1 - self.points(who).min(KEY_POINTS - 1));
            self.pawn_mut(who).points += n;
        }
        if has(self, 390) && self.points(who) >= 10 && !self.team_key(who.0) {
            self.fire(who, 390);
            self.gain((who, 390), who, KEY_POINTS)?;
        }
        if has(self, 431) && self.points(who) > 0 {
            let allies = self.allies(who);
            if let Some(ally) = self.pick(who, 431, "who gets its points?", &allies, true)? {
                self.fire(who, 431);
                self.donate(who, ally, None)?;
            }
        }
        if has(self, 753) && self.points(who) > 0 {
            self.fire(who, 753);
            let n = 2.min((KEY_POINTS - 1).saturating_sub(self.points(who)));
            self.pawn_mut(who).points += n;
        }
        if has(self, 811) && worth > 0 {
            for a in self.allies_near(who, 3) {
                self.fire(who, 811);
                self.gain((who, 811), a, 1)?;
            }
        }
        for w in self.goal(724) {
            if w.0 == who.0 && on {
                self.fire(w, 724);
                self.gain((w, 724), who, 1)?;
            }
        }
        if has(self, 980) {
            let kit = self.kits[foe.0][foe.1].clone();
            if !kit.is_empty() && self.may(who, 980, &format!("take {}?", self.kit_name(&kit)))? {
                self.fire(who, 980);
                self.set_kit(who, kit);
            }
        }
        if has(self, 997)
            && !self.kits[foe.0][foe.1].is_empty()
            && self.may(who, 997, "silence it for ever?")?
        {
            self.fire(who, 997);
            self.affect(Kind::Mute, foe, who, 997, End::Never);
        }
        if has(self, 190) {
            self.offer((who, 190), who, 3)?;
        }
        for w in self.on(193) {
            if w.0 == who.0 && w != who {
                self.offer((w, 193), w, 5)?;
            }
        }
        if has(self, 194) {
            self.offer_all((who, 194), 2)?;
        }
        for w in self.on(837) {
            if w.0 == who.0 && self.next_to(w, who) {
                self.offer((w, 837), w, 2)?;
            }
        }
        for w in self.on(880) {
            if w.0 == who.0 && w != who && self.near(w, who, 6) {
                self.offer((w, 880), w, plan.path.len() as i64)?;
            }
        }
        Ok(())
    }

    /// What the abilities of the captured pawn and its team do.
    fn victim_effects(
        &mut self,
        who: Who,
        foe: Who,
        plan: &Plan,
        cell: usize,
        was: &Pawn,
        home: bool,
    ) -> Res {
        // The pawn's own work though it is at home now.
        let own = |game: &Self, id: u16| game.own(foe, id);
        let team = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == foe.0);
            pawns
        };
        for w in team(self, 134) {
            self.fire(w, 134);
            self.set(w, 134, 1);
        }
        for w in team(self, 217) {
            self.set(w, 217, 1);
        }
        for w in team(self, 369) {
            self.set(w, 369, 1);
        }
        if own(self, 246) {
            self.fire(foe, 246);
            self.effects.retain(|e| e.ability != 246 || e.by != foe);
            self.affect(Kind::Marked, who, foe, 246, End::Never);
        }
        if own(self, 248) && home {
            self.fire(foe, 248);
            self.set(foe, 248, cell as i64 + 1);
        }
        if own(self, 247) {
            self.stun(foe, 247, who)?;
        }
        if own(self, 249) && self.points(who) > 0 {
            self.fire(foe, 249);
            let n = self.points(who);
            self.lose((foe, 249), who, n)?;
        }
        if own(self, 252) {
            self.fire(foe, 252);
            let end = self.next_turn(who.0);
            self.affect(Kind::NoPass, (who.0, TEAM), foe, 252, end);
        }
        if own(self, 267) {
            self.fire(foe, 267);
            self.mark(foe, 267, cell, 0, Some(foe.0));
        }
        if own(self, 260) {
            let allies = self.allies(foe);
            if let Some(a) = self.pick(foe, 260, "which ally is protected?", &allies, false)? {
                self.fire(foe, 260);
                self.shield(a, 260);
            }
        }
        if own(self, 277) {
            self.fire(foe, 277);
            self.set(foe, 277, (self.var(foe, 277) + 1).min(3));
        }
        if own(self, 491) && was.has_key {
            self.set(foe, 491, 1);
        }
        if own(self, 32) && home {
            self.fire(foe, 32);
            let end = self.next_turn(foe.0);
            self.affect(Kind::AnyExit, foe, foe, 32, end);
        }
        for w in team(self, 33) {
            if w != foe && home {
                self.fire(w, 33);
                let end = self.next_turn(foe.0);
                self.affect(Kind::AnyExit, foe, w, 33, end);
            }
        }
        if own(self, 810) {
            let mut rich: Vec<Who> = self.of(who.0).collect();
            rich.retain(|&p| self.points(p) > 0);
            if let Some(p) = self.pick((who.0, 0), 0, "which pawn loses 3 points?", &rich, false)? {
                self.fire(foe, 810);
                self.lose((foe, 810), p, 3)?;
            }
        }
        if own(self, 817) && was.points == 0 && !was.has_key {
            let allies = self.allies(foe);
            if let Some(a) = self.pick(foe, 817, "who gets 2 points?", &allies, false)? {
                self.fire(foe, 817);
                self.gain((foe, 817), a, 2)?;
            }
        }
        for w in team(self, 272) {
            if w != foe && self.cell(w).is_some() {
                self.fire(w, 272);
                self.gain((w, 272), w, 2)?;
            }
        }
        for w in team(self, 809) {
            if self.points(who) > 0 && self.cell(w).is_some() {
                self.fire(w, 809);
                let taken = self.lose((w, 809), who, 2)?;
                self.gain((w, 809), w, taken)?;
            }
        }
        if own(self, 999) && !self.kits[who.0][who.1].is_empty() && self.hit(foe, 999, who)? {
            self.fire(foe, 999);
            self.affect(Kind::Mute, who, foe, 999, End::Never);
        }
        // What moves the captor.
        if own(self, 251) && self.cell(who).is_some() && self.hit(foe, 251, who)? {
            self.fire(foe, 251);
            if plan.from <= self.board.entry_steps() {
                self.jump_to(who, plan.from, false)?;
            }
        }
        if own(self, 261) {
            self.fire(foe, 261);
            self.hop((foe, 261), who, -3, false)?;
        }
        for w in team(self, 273) {
            if w != foe && self.near_cell(w, cell, 3) {
                self.fire(w, 273);
                self.hop((w, 273), who, -2, false)?;
            }
        }
        if own(self, 245) || (own(self, 475) && was.has_key) {
            let id = if own(self, 245) { 245 } else { 475 };
            self.fire(foe, id);
            let points = self.points(who);
            if self.cell(who).is_some() {
                self.strike(foe, id, who)?;
                if id == 245 && self.at_home(who) {
                    self.pawn_mut(who).points = points;
                }
            }
        }
        for (id, when) in [(196, true), (477, was.has_key)] {
            for w in team(self, id) {
                if w != foe && when && self.near_cell(w, cell, 6) && self.cell(who).is_some() {
                    let at = self.cell(who);
                    if self.may(w, id, "capture that pawn at once?")? {
                        self.fire(w, id);
                        self.strike(w, id, who)?;
                        if let Some(at) = at {
                            self.jump(w, at, false)?;
                        }
                    }
                }
            }
        }
        // What moves its team.
        if own(self, 250) {
            self.fire(foe, 250);
            self.offer_any((foe, 250), 10, true)?;
        }
        if own(self, 268) {
            self.fire(foe, 268);
            self.offer_any((foe, 268), 10, true)?;
        }
        if own(self, 262) {
            self.fire(foe, 262);
            let value = self.die()?;
            self.offer_any((foe, 262), i64::from(value), true)?;
        }
        if own(self, 266) {
            let mut others = self.homebodies(foe.0);
            others.retain(|&p| p != foe && self.can_exit(p));
            if let Some(p) = self.pick(foe, 266, "who comes out?", &others, true)? {
                self.fire(foe, 266);
                self.come_out(p, false)?;
            }
        }
        for w in self.den(27) {
            if w.0 == foe.0 && w != foe && self.can_exit(w) && self.may(w, 27, "come out?")? {
                self.fire(w, 27);
                self.come_out(w, false)?;
            }
        }
        Ok(())
    }

    /// What the abilities of other pawns do after a capture.
    fn witness_effects(&mut self, who: Who, foe: Who, _plan: &Plan, cell: usize) -> Res {
        for w in self.on(162) {
            if w.0 != who.0 && w.0 != foe.0 {
                self.offer((w, 162), w, 5)?;
            }
        }
        for w in self.on(174) {
            if w != foe && self.near_cell(w, cell, 6) {
                self.fire(w, 174);
                self.gain((w, 174), w, 2)?;
            }
        }
        for w in self.on(892) {
            if w.0 == foe.0 && w != foe && self.near_cell(w, cell, 6) {
                self.offer((w, 892), w, 2)?;
            }
        }
        Ok(())
    }

    /// The bonus of a capture.
    fn pay_capture(&mut self, who: Who, foe: Who, was: &Pawn, cell: usize) -> Res {
        let mut n = CAPTURE_BONUS;
        let mut own = false;
        let sure = self.keeps_bonus(who.0);
        let team = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == foe.0);
            pawns
        };
        // More, by the captor: the best one.
        for (id, when, worth) in [
            (191, true, 30),
            (204, was.has_key, 30),
            (213, true, 30),
            (214, self.var(who, 214) == self.code(foe), 40),
            (217, self.var(who, 217) == 1, 30),
            (218, true, 30),
            (219, self.var(who, 219) == 0, 40),
            (480, self.has_key(who), 30),
            (800, was.points >= 10, 30),
            (
                847,
                self.foes(who.0).iter().any(|&f| self.next_to(f, who)),
                25,
            ),
            (885, self.is_last(who.0), 30),
        ] {
            if when && self.own(who, id) {
                self.fire(who, id);
                own |= id == 213;
                n = n.max(worth);
                match id {
                    217 => self.set(who, 217, 0),
                    219 => self.set(who, 219, 1),
                    _ => {}
                }
            }
        }
        if was.has_key && self.own(foe, 466) {
            self.fire(foe, 466);
            n = n.max(30);
        }
        // Less, by the captured team.
        if !sure {
            let less = [
                (256, self.at_home(foe)),
                (268, true),
                (754, was.points >= 10),
            ];
            for (id, when) in less {
                let holders = if id == 256 {
                    self.den(256)
                } else {
                    team(self, id)
                };
                for w in holders {
                    if when && w.0 == foe.0 && (id == 256 || w == foe) {
                        self.fire(w, id);
                        n = n.min(10);
                    }
                }
            }
            for w in self.hall(705) {
                if w.0 == foe.0 {
                    self.fire(w, 705);
                    n = 0;
                }
            }
            for (id, when) in [(244, true), (465, was.has_key)] {
                if when && self.own(foe, id) {
                    self.fire(foe, id);
                    n = 0;
                }
            }
        }
        if n == 0 {
            return Ok(());
        }
        if self.own(who, 238) {
            self.fire(who, 238);
            if self.die()? <= 3 {
                return Ok(());
            }
            n = 40;
        }
        if self.own(who, 215) && self.may(who, 215, "roll again instead of the bonus?")? {
            self.fire(who, 215);
            self.extra.push(false);
            return Ok(());
        }
        if self.own(who, 201) && !self.team_key(who.0) && self.cell(who).is_some() {
            let numbers: Vec<u32> = (0..=5).collect();
            let banked =
                self.pick_number(who, 201, "how many of the squares are points?", &numbers)?;
            if banked > 0 {
                self.fire(who, 201);
                self.gain((who, 201), who, banked)?;
                n -= banked;
            }
        }
        let mut bonus = Bonus {
            n,
            earner: who.1,
            capture: true,
            own,
        };
        for w in team(self, 230) {
            let mut pawns: Vec<Who> = self.of(who.0).collect();
            pawns.retain(|&p| self.can_hop(p, i64::from(n)));
            if let Some(p) = self.pick(w, 230, "which foe uses the bonus?", &pawns, false)? {
                self.fire(w, 230);
                (bonus.earner, bonus.own) = (p.1, true);
            }
        }
        if self.own(who, 200) && self.may(who, 200, "split the bonus in two?")? {
            self.fire(who, 200);
            let numbers: Vec<u32> = (1..bonus.n).collect();
            let first = self.pick_number(who, 200, "how many squares first?", &numbers)?;
            let rest = Bonus {
                n: bonus.n - first,
                ..bonus
            };
            bonus.n = first;
            self.award(who.0, rest, Some(cell))?;
        }
        if !sure {
            for w in team(self, 232) {
                if self.near_cell(w, cell, 6) {
                    self.fire(w, 232);
                    self.late.push((who.0, bonus));
                    return Ok(());
                }
            }
        }
        self.award(who.0, bonus, Some(cell))
    }

    /// true if foe abilities cannot touch a team's bonuses.
    fn keeps_bonus(&self, player: usize) -> bool {
        self.any(234).iter().any(|w| w.0 == player)
    }

    /// Gives a team a bonus.
    pub(super) fn award(&mut self, player: usize, mut bonus: Bonus, cell: Option<usize>) -> Res {
        let team = |game: &Self, id: u16| {
            let mut pawns = game.any(id);
            pawns.retain(|w| w.0 == player);
            pawns
        };
        for w in team(self, 222) {
            self.fire(w, 222);
            bonus.n += self.die()?;
        }
        for w in self.goal(728) {
            if w.0 == player {
                self.fire(w, 728);
                bonus.n += 5;
            }
        }
        for w in team(self, 227) {
            if self.may(w, 227, &format!("double the bonus of {}?", bonus.n))? {
                self.fire(w, 227);
                bonus.n *= 2;
            }
        }
        for w in team(self, 233) {
            if self.cell(w).is_some() {
                self.fire(w, 233);
                self.gain((w, 233), w, 1)?;
            }
        }
        for w in self.on(224) {
            if w.0 != player {
                self.offer((w, 224), w, 3)?;
            }
        }
        for w in self.on(225) {
            let close = cell.is_some_and(|c| self.near_cell(w, c, 6));
            if w.0 != player && close && !self.keeps_bonus(player) {
                self.fire(w, 225);
                bonus.n = bonus.n.saturating_sub(5);
                self.offer((w, 225), w, 5)?;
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

    /// The pawn a foe's ability works on, if any: some pawns stop it or turn it
    /// back.
    pub(super) fn aim(&mut self, by: Who, id: u16, target: Who) -> Res<Option<Who>> {
        if by.0 == target.0 {
            return Ok(Some(target));
        }
        if self.is_proof(target) {
            return Ok(None);
        }
        let name = if id == 0 { "it" } else { catalog::get(id).name };
        for w in self.any(1006) {
            if w.0 == target.0 && self.may(w, 1006, &format!("cancel {name}?"))? {
                self.fire(w, 1006);
                return Ok(None);
            }
        }
        for w in self.on(995) {
            if w.0 != by.0 && self.near(w, by, 6) {
                self.fire(w, 995);
                self.gain((w, 995), w, 1)?;
            }
        }
        if self.own(target, 983) && id != 0 {
            self.set(target, 983, i64::from(id));
        }
        if self.has(target, 1008) {
            self.offer((target, 1008), target, 2)?;
        }
        if self.own(target, 1005) && self.may(target, 1005, &format!("turn {name} back?"))? {
            self.fire(target, 1005);
            return Ok((!self.is_proof(by)).then_some(by));
        }
        Ok(Some(target))
    }

    /// true if a foe's ability works on a pawn.
    pub(super) fn hit(&mut self, by: Who, id: u16, target: Who) -> Res<bool> {
        Ok(self.aim(by, id, target)? == Some(target))
    }

    /// Nobody captures a pawn until its next turn.
    pub(super) fn shield(&mut self, who: Who, ability: u16) {
        self.affect(Kind::Shield, who, who, ability, End::Start(who.0));
    }

    /// A pawn does not move on its next turn.
    pub(super) fn stun(&mut self, by: Who, id: u16, target: Who) -> Res {
        if let Some(target) = self.aim(by, id, target)? {
            self.fire(by, id);
            let end = self.next_turn(target.0);
            self.affect(Kind::NoMove, target, by, id, end);
        }
        Ok(())
    }

    /// Sends a foe home with an ability. It is not a capture: it earns nothing.
    /// true if it went.
    pub(super) fn strike(&mut self, by: Who, id: u16, target: Who) -> Res<bool> {
        let Some(target) = self.aim(by, id, target)? else {
            return Ok(false);
        };
        if self.cell(target).is_none() {
            return Ok(false);
        }
        self.news.push(format!(
            "sent pawn {} of player {} home",
            self.name(target),
            target.0 + 1
        ));
        if self.has_key(target) {
            self.lose_key(target, Some(by), 0)?;
        }
        self.send_home(target);
        Ok(true)
    }

    /// Puts a pawn at home, with nothing.
    pub(super) fn send_home(&mut self, who: Who) {
        self.put(who, None, &[]);
        self.effects.retain(|e| {
            e.who != who || matches!(e.kind, Kind::Mute | Kind::AnyExit | Kind::NoExit)
        });
        for id in [9, 59, 84, 94, 115, 142, 145, 379, 380, 663, 1009] {
            self.set(who, id, 0);
        }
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

    /// Takes points from a foe, and returns how many.
    pub(super) fn lose(&mut self, by: (Who, u16), who: Who, n: u32) -> Res<u32> {
        let mut n = self.amp(by.0, i64::from(n)) as u32;
        let mut who = who;
        if by.0 .0 != who.0 {
            let guarded = self
                .on(828)
                .iter()
                .any(|&w| w.0 == who.0 && self.with(w, who));
            if guarded || self.own(who, 755) {
                return Ok(0);
            }
            match self.aim(by.0, by.1, who)? {
                Some(target) => who = target,
                None => return Ok(0),
            }
        }
        n = n.min(self.points(who));
        self.pay(who, n);
        if n > 0 && self.has(who, 815) && by.0 .0 != who.0 && self.cell(by.0).is_some() {
            self.fire(who, 815);
            self.hop((who, 815), by.0, -2, false)?;
        }
        Ok(n)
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

    pub(super) fn kit_name(&self, kit: &[u16]) -> String {
        let names: Vec<&str> = kit.iter().map(|&id| catalog::get(id).name).collect();
        names.join(" and ")
    }
}
