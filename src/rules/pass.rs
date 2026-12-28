//! Passing the key: how far it goes and who duels it.

use super::*;

/// A pass that could be made.
#[derive(Clone, Debug)]
pub(super) struct Throw {
    pub from: Who,
    pub to: Who,
    back: bool,
    /// Squares it travels.
    reach: usize,
    /// The foes that duel it, from the carrier on.
    foes: Vec<Who>,
    /// The roll it spends.
    value: u32,
    /// The abilities that make it possible.
    used: Vec<(Who, u16)>,
}

impl Match {
    /// The foes, as (player, pawn), that duel a pass of the key to a pawn,
    /// starting from the carrier; `None` if it is out of reach. If it can be
    /// reached both ways round, the pass goes the way with fewer duels.
    pub fn pass_duels(&self, to: usize, value: u32) -> Option<Vec<Who>> {
        self.throw_to((self.turn, to), value).map(|t| t.foes)
    }

    pub(super) fn throw_to(&self, to: Who, value: u32) -> Option<Throw> {
        let bound = |from: Who| self.is_bound(from, Only::Pass);
        self.of(to.0)
            .filter(|&p| self.has_key(p) && !bound(p))
            .find_map(|from| self.throw_from(from, to, value))
    }

    /// The best way to pass the key from a pawn to another one.
    pub(super) fn throw_from(&self, from: Who, to: Who, value: u32) -> Option<Throw> {
        if self.own(from, Rule::KeepKey).is_some() || self.has_key(to) {
            return None;
        }
        let ways = [false, true].into_iter();
        ways.filter_map(|back| self.throw(from, to, value, back))
            .min_by_key(|t| t.foes.len())
    }

    /// Squares strictly between two, one way or the other.
    fn between(&self, from: usize, reach: usize, back: bool) -> Vec<usize> {
        let sign = if back { -1 } else { 1 };
        (1..reach as i64)
            .map(|n| self.shift(from, n * sign))
            .collect()
    }

    fn throw(&self, from: Who, to: Who, value: u32, back: bool) -> Option<Throw> {
        let (at, end) = (self.cell(from)?, self.cell(to)?);
        let reach = if back {
            self.dist(end, at)
        } else {
            self.dist(at, end)
        };
        if reach == 0 {
            return None;
        }
        let crossed = self.between(at, reach, back);
        if self.is_banned(from, end) {
            return None;
        }
        let used = self.pass_range(from, to, value, back, reach, &crossed)?;
        let mut throw = Throw {
            from,
            to,
            back,
            reach,
            foes: Vec::new(),
            value,
            used,
        };
        throw.foes = self.duelists(&throw, at, &crossed);
        Some(throw)
    }

    /// true if a foe's ability forbids a pass.
    fn is_banned(&self, from: Who, end: usize) -> bool {
        self.theirs_on(from.0, Rule::BanPassFrom)
            .any(|s| self.near(s.who, from, s.reach))
            || self
                .theirs_on(from.0, Rule::BanPassTo)
                .any(|s| self.near_cell(s.who, end, s.reach))
    }

    /// The abilities a pass needs to get that far, or `None` if it cannot.
    fn pass_range(
        &self,
        from: Who,
        to: Who,
        value: u32,
        back: bool,
        reach: usize,
        crossed: &[usize],
    ) -> Option<Vec<(Who, u16)>> {
        let mut used = Vec::new();
        let forward = self.has(from, Rule::PassForward);
        if forward.is_some() && back {
            return None;
        }
        let mut need = reach as i64;
        for s in self.theirs_on(from.0, Rule::JamPass) {
            if self.cell(s.who).is_some_and(|c| crossed.contains(&c)) {
                need += s.n;
            }
        }
        let mut range = i64::from(self.roll_worth(from.0, value));
        if need <= range {
            return Some(used);
        }
        // Each one only counts if it is needed.
        if let Some(s) = forward {
            range *= s.n;
            used.push(s.by());
        }
        for (w, rule) in [(from, Rule::PassFrom), (to, Rule::PassTo)] {
            if let Some(s) = self.has(w, rule).filter(|_| need > range) {
                range += s.n;
                used.push(s.by());
            }
        }
        if need <= range {
            return Some(used);
        }
        let safe = self.has(from, Rule::PassSafeToSafe);
        let s = safe
            .filter(|s| self.on_safe(to) && reach <= s.reach)
            .or_else(|| self.has(from, Rule::PassAnywhere))?;
        used.push(s.by());
        Some(used)
    }

    /// The foes that duel a pass, in order, some of them twice.
    fn duelists(&self, throw: &Throw, at: usize, crossed: &[usize]) -> Vec<Who> {
        let (from, to) = (throw.from, throw.to);
        let far = |c: usize| {
            if throw.back {
                self.dist(c, at)
            } else {
                self.dist(at, c)
            }
        };
        let mut foes: Vec<(usize, Who)> = Vec::new();
        for f in self.foes(from.0) {
            let Some(cell) = self.cell(f) else { continue };
            let watched = |reach: usize| {
                crossed
                    .iter()
                    .copied()
                    .filter(|&c| self.gap(c, cell) <= reach)
                    .map(far)
                    .min()
            };
            let mut place = crossed.contains(&cell).then(|| far(cell));
            if place.is_none() {
                let watch = self.has(f, Rule::WatchPasses);
                place = watch.and_then(|s| watched(s.reach));
            }
            let Some(place) = place else { continue };
            foes.push((place, f));
            if self.is_bribed(f) {
                foes.push((place, f));
            }
        }
        foes.sort_unstable();
        let mut foes: Vec<Who> = foes.into_iter().map(|(_, f)| f).collect();
        // Those who let it go.
        let blind = self.has(from, Rule::SkipDuels);
        if blind.is_some_and(|s| self.var(from, s.id) == self.code(to)) {
            return Vec::new();
        }
        let team = self.team_on(from.0);
        let covered = self.has(from, Rule::CoverPasses).is_some();
        foes.retain(|&f| {
            let crossfire = self.ours_on(from.0, Rule::Crossfire).any(|s| {
                let w = s.who;
                self.near(w, from, s.reach)
                    && self.cell(f).is_some_and(|c| {
                        self.cell(w)
                            .is_some_and(|x| self.gap(x, c) + self.gap(c, at) == self.gap(x, at))
                    })
            });
            !(crossfire || (covered && team.iter().any(|&w| self.next_to(w, f))))
        });
        foes
    }

    /// true if a foe has paid to duel the next pass twice.
    fn is_bribed(&self, foe: Who) -> bool {
        let bribe = self.holds(foe, Rule::BribeDuel);
        bribe.is_some_and(|id| self.var(foe, id) == 1)
    }

    /// Offers to pass the key from a pawn with a value, to any ally in reach or
    /// to a given one. true if it was passed.
    pub(super) fn offer_throw(
        &mut self,
        from: Who,
        value: u32,
        id: u16,
        to: Option<Who>,
    ) -> Res<bool> {
        let mut allies = self.allies(from);
        allies
            .retain(|&a| to.is_none_or(|to| to == a) && self.throw_from(from, a, value).is_some());
        let text = format!("pass the key with a {value} to whom?");
        let Some(to) = self.pick(from, id, &text, &allies, true)? else {
            return Ok(false);
        };
        let Some(throw) = self.throw_from(from, to, value) else {
            return Ok(false);
        };
        self.throw_key(throw)?;
        Ok(true)
    }

    /// Passes the key, with its duels.
    pub(super) fn throw_key(&mut self, mut throw: Throw) -> Res {
        let (from, to) = (throw.from, throw.to);
        for (w, id) in throw.used.clone() {
            self.fire(w, id);
        }
        if from.0 == self.turn {
            self.last_used = Some(to.1);
            self.memory.used.insert(from.1);
        }
        self.news
            .push(format!("passed the key to pawn {}", self.name(to)));
        if let Some(again) = self.throw_from(from, to, throw.value) {
            throw.foes = again.foes;
        }
        self.credit_skips(&throw);
        if let Some(id) = self.holds(from, Rule::SkipDuels) {
            self.set(from, id, 0);
        }
        for foe in throw.foes.clone() {
            if self.at_home(foe) {
                continue;
            }
            let (ours, theirs) = self.duel(&throw, foe)?;
            let player = foe.0 + 1;
            if ours <= theirs {
                self.news.push(format!(
                    "lost the duel {ours}–{theirs} to player {player}, who destroyed the key"
                ));
                return self.intercepted(&throw, foe);
            }
            self.news.push(format!(
                "won the duel {ours}–{theirs} against player {player}"
            ));
            self.won_duel(&throw, foe)?;
        }
        self.caught(&throw)
    }

    /// Notes the abilities that kept foes out of a pass.
    fn credit_skips(&mut self, throw: &Throw) {
        let from = throw.from;
        let Some(at) = self.cell(from) else {
            return;
        };
        let crossed = self.between(at, throw.reach, throw.back);
        let foes = crossed
            .iter()
            .flat_map(|&c| self.on_cell(c))
            .filter(|f| f.0 != from.0)
            .count();
        if foes > throw.foes.len() {
            let cover = self.has(from, Rule::CoverPasses);
            let blind = self.has(from, Rule::SkipDuels);
            let blind = blind.filter(|s| self.var(from, s.id) != 0);
            for s in cover.into_iter().chain(blind) {
                self.fire(from, s.id);
            }
            for s in self.ours_on(from.0, Rule::Crossfire) {
                self.fire(s.who, s.id);
            }
        }
        for &f in &throw.foes {
            if let Some(s) = self.has(f, Rule::WatchPasses) {
                self.fire(f, s.id);
            }
            if self.is_bribed(f) {
                if let Some(s) = self.has(f, Rule::BribeDuel) {
                    self.fire(f, s.id);
                }
            }
            if let Some(id) = self.holds(f, Rule::BribeDuel) {
                self.set(f, id, 0);
            }
        }
    }

    /// The rolls of one duel over a pass. It needs the higher one to win.
    fn duel(&mut self, throw: &Throw, foe: Who) -> Res<(u32, u32)> {
        self.dueled = true;
        let (from, to) = (throw.from, throw.to);
        let ours = self.die()?;
        let theirs = self.foe_die(foe)?;
        let (a, b) = self.duel_total(throw, ours, theirs);
        if a > b {
            return Ok((a, b));
        }
        // Another chance.
        let nerve = [from, to]
            .into_iter()
            .find_map(|w| self.has(w, Rule::RerollDuel));
        if let Some(s) = nerve {
            if self.may(s.who, s.id, "reroll your die?")? {
                self.fire(s.who, s.id);
                let ours = self.die()?;
                return Ok(self.duel_total(throw, ours, theirs));
            }
        }
        Ok((a, b))
    }

    fn foe_die(&mut self, foe: Who) -> Res<u32> {
        if let Some(s) = self.has(foe, Rule::FixDuel) {
            if self.may(foe, s.id, &format!("count your roll as {}?", s.n))? {
                self.fire(foe, s.id);
                return Ok(s.count());
            }
        }
        self.die()
    }

    /// Both rolls of a duel with all that changes them.
    fn duel_total(&mut self, throw: &Throw, ours: u32, theirs: u32) -> (u32, u32) {
        let from = throw.from;
        let (mut a, mut b) = (ours, theirs);
        let cap = self.has(from, Rule::CapFoeDuel);
        if let Some(s) = cap.filter(|s| b > s.count()) {
            self.fire(from, s.id);
            b = s.count();
        }
        let Some(at) = self.cell(from) else {
            return (a, b);
        };
        let crossed = self.between(at, throw.reach, throw.back);
        let escorts = self
            .allies(from)
            .iter()
            .filter(|&&p| self.cell(p).is_some_and(|c| crossed.contains(&c)))
            .count();
        let escort = self.has(from, Rule::EscortDuel);
        if let Some(s) = escort.filter(|_| escorts > 0) {
            self.fire(from, s.id);
            a += (escorts as u32).min(s.count());
        }
        (a, b)
    }

    /// What winning a duel does to the foe.
    fn won_duel(&mut self, throw: &Throw, foe: Who) -> Res {
        let from = throw.from;
        if self.cell(foe).is_none() {
            return Ok(());
        }
        if let Some(s) = self.has(from, Rule::StrikeDuelLoser) {
            if self.is_lone(foe) && !self.is_loaded(foe) {
                self.fire(from, s.id);
                self.strike(foe)?;
            }
        }
        Ok(())
    }

    /// A foe intercepts the pass.
    fn intercepted(&mut self, throw: &Throw, foe: Who) -> Res {
        let (from, to) = (throw.from, throw.to);
        let saves = [from, to]
            .into_iter()
            .find_map(|w| self.has(w, Rule::DropLostKey));
        if let (Some(s), Some(cell)) = (saves, self.cell(foe)) {
            self.fire(s.who, s.id);
            self.pawn_mut(from).has_key = false;
            self.mark(s.who, s.id, cell, 0, None);
            self.news.push("but the key was saved".into());
        } else {
            self.lose_key(from)?;
        }
        if self.cell(foe).is_none() {
            return Ok(());
        }
        // What the foe gets.
        if let Some(s) = self.has(foe, Rule::MoveOnStop) {
            // None, if the target is not on the track.
            let steps = self.toward(foe, to) * s.n;
            if steps != 0 {
                self.offer(s.by(), foe, steps)?;
            }
        }
        if let Some(s) = self.has(foe, Rule::TeamMoveOnStop) {
            self.fire(foe, s.id);
            self.offer_any(s.by(), s.n, true)?;
        }
        Ok(())
    }

    /// The pass gets to its target.
    fn caught(&mut self, throw: &Throw) -> Res {
        let (from, to) = (throw.from, throw.to);
        if self.cell(from).is_none() {
            return Ok(());
        }
        self.pawn_mut(from).has_key = false;
        self.take_key(to)?;
        if let Some(s) = self.has(to, Rule::ShieldOnCatch) {
            self.fire(to, s.id);
            self.shield(to, s.id);
        }
        let spare = i64::from(throw.value) - throw.reach as i64;
        if spare <= 0 {
            return Ok(());
        }
        if let Some(s) = self.has(from, Rule::FollowPass) {
            self.offer(s.by(), from, spare)?;
        }
        let relay = self.has(to, Rule::RelayPass);
        if let Some(s) = relay.filter(|_| self.has_key(to)) {
            let mut next = self.allies(to);
            next.retain(|&a| a != from && self.throw_from(to, a, spare as u32).is_some());
            if let Some(a) = self.pick(to, s.id, "send the key on?", &next, true)? {
                if let Some(again) = self.throw_from(to, a, spare as u32) {
                    self.fire(to, s.id);
                    return self.throw_key(again);
                }
            }
        }
        Ok(())
    }
}
