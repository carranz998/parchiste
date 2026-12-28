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
        if self.own(from, 377) || self.has_key(to) {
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
        let foe = |id: u16, test: &dyn Fn(Who) -> bool| {
            self.on(id).iter().any(|&w| w.0 != from.0 && test(w))
        };
        foe(635, &|w| self.near(w, from, 3)) || foe(608, &|w| self.near_cell(w, end, 2))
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
        if self.has(from, 539) && back {
            return None;
        }
        let mut need = reach as i64;
        for w in self.on(609) {
            if w.0 != from.0 && self.cell(w).is_some_and(|c| crossed.contains(&c)) {
                need += 2;
            }
        }
        let mut range = i64::from(self.roll_worth(from.0, value));
        if need <= range {
            return Some(used);
        }
        // Each one only counts if it is needed.
        if self.has(from, 539) {
            range *= 2;
            used.push((from, 539));
        }
        for (w, id) in [(from, 467), (to, 549)] {
            if need > range && self.has(w, id) {
                range += 2;
                used.push((w, id));
            }
        }
        if need <= range {
            return Some(used);
        }
        for (w, id, when) in [
            (
                from,
                541,
                self.on_safe(from) && self.on_safe(to) && reach <= 12,
            ),
            (from, 538, true),
        ] {
            if when && self.has(w, id) {
                used.push((w, id));
                return Some(used);
            }
        }
        None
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
            if place.is_none() && self.has(f, 599) {
                place = watched(1);
            }
            let Some(place) = place else { continue };
            foes.push((place, f));
            if self.var(f, 787) == 1 {
                foes.push((place, f));
            }
        }
        foes.sort_unstable();
        let mut foes: Vec<Who> = foes.into_iter().map(|(_, f)| f).collect();
        // Those who let it go.
        if self.has(from, 595) && self.var(from, 595) == self.code(to) {
            return Vec::new();
        }
        let team = self.team_on(from.0);
        let covered = self.has(from, 576);
        foes.retain(|&f| {
            let crossfire = self.on(877).iter().any(|&w| {
                w.0 == from.0
                    && self.near(w, from, 6)
                    && self.cell(f).is_some_and(|c| {
                        self.cell(w)
                            .is_some_and(|x| self.gap(x, c) + self.gap(c, at) == self.gap(x, at))
                    })
            });
            !(crossfire || (covered && team.iter().any(|&w| self.next_to(w, f))))
        });
        foes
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
        self.set(from, 595, 0);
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
            for id in [576, 595] {
                if self.has(from, id) && (id != 595 || self.var(from, 595) != 0) {
                    self.fire(from, id);
                }
            }
            for w in self.on(877) {
                if w.0 == from.0 {
                    self.fire(w, 877);
                }
            }
        }
        for &f in &throw.foes {
            for id in [599, 787] {
                if self.has(f, id) && (id != 787 || self.var(f, 787) == 1) {
                    self.fire(f, id);
                }
            }
            self.set(f, 787, 0);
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
        let nerve = [from, to].into_iter().find(|&w| self.has(w, 554));
        if let Some(w) = nerve {
            if self.may(w, 554, "reroll your die?")? {
                self.fire(w, 554);
                let ours = self.die()?;
                return Ok(self.duel_total(throw, ours, theirs));
            }
        }
        Ok((a, b))
    }

    fn foe_die(&mut self, foe: Who) -> Res<u32> {
        if self.has(foe, 601) && self.may(foe, 601, "count your roll as 4?")? {
            self.fire(foe, 601);
            return Ok(4);
        }
        self.die()
    }

    /// Both rolls of a duel with all that changes them.
    fn duel_total(&mut self, throw: &Throw, ours: u32, theirs: u32) -> (u32, u32) {
        let from = throw.from;
        let (mut a, mut b) = (ours, theirs);
        if b > 4 && self.has(from, 578) {
            self.fire(from, 578);
            b = 4;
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
        if escorts > 0 && self.has(from, 561) {
            self.fire(from, 561);
            a += escorts.min(2) as u32;
        }
        (a, b)
    }

    /// What winning a duel does to the foe.
    fn won_duel(&mut self, throw: &Throw, foe: Who) -> Res {
        let from = throw.from;
        if self.cell(foe).is_none() {
            return Ok(());
        }
        if self.has(from, 565) && self.is_lone(foe) && !self.is_loaded(foe) {
            self.fire(from, 565);
            self.strike(foe)?;
        }
        Ok(())
    }

    /// A foe intercepts the pass.
    fn intercepted(&mut self, throw: &Throw, foe: Who) -> Res {
        let (from, to) = (throw.from, throw.to);
        let mut saved = false;
        for w in [from, to] {
            if let (false, true, Some(cell)) = (saved, self.has(w, 497), self.cell(foe)) {
                self.fire(w, 497);
                self.pawn_mut(from).has_key = false;
                self.mark(w, 497, cell, 0, None);
                saved = true;
            }
        }
        if saved {
            self.news.push("but the key was saved".into());
        } else {
            self.lose_key(from)?;
        }
        if self.cell(foe).is_none() {
            return Ok(());
        }
        // What the foe gets.
        if self.has(foe, 616) && self.cell(to).is_some() {
            let steps = self.toward(foe, to) * 3;
            if steps != 0 {
                self.offer((foe, 616), foe, steps)?;
            }
        }
        if self.has(foe, 602) {
            self.fire(foe, 602);
            self.offer_any((foe, 602), 10, true)?;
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
        if self.has(to, 523) {
            self.fire(to, 523);
            self.shield(to, 523);
        }
        let spare = i64::from(throw.value) - throw.reach as i64;
        if self.has(from, 517) && spare > 0 {
            self.offer((from, 517), from, spare)?;
        }
        if self.has_key(to) && self.has(to, 535) && spare > 0 {
            let mut next = self.allies(to);
            next.retain(|&a| a != from && self.throw_from(to, a, spare as u32).is_some());
            if let Some(a) = self.pick(to, 535, "send the key on?", &next, true)? {
                if let Some(again) = self.throw_from(to, a, spare as u32) {
                    self.fire(to, 535);
                    return self.throw_key(again);
                }
            }
        }
        Ok(())
    }
}
