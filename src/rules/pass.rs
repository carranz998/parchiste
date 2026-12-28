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
        if self.is_banned(from, &crossed) {
            return None;
        }
        let used = self.pass_range(from, value, reach)?;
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

    /// true if something forbids a pass, by where it starts or the squares it
    /// goes past.
    pub(super) fn is_banned(&self, from: Who, crossed: &[usize]) -> bool {
        self.theirs_on(from.0, Rule::BanPassFrom)
            .any(|s| self.near(s.who, from, s.reach))
            || self.theirs_on(from.0, Rule::BanPassAcross).any(|s| {
                self.cell(s.who).is_some_and(|c| crossed.contains(&c)) && !self.on_safe(s.who)
            })
            || crossed.iter().any(|&c| self.is_marked(c, Marker::Fog))
            || self.under(Kind::NoPass, from)
    }

    /// The abilities a pass needs to get that far, or `None` if it cannot.
    fn pass_range(&self, from: Who, value: u32, reach: usize) -> Option<Vec<(Who, u16)>> {
        let need = reach as i64;
        let range = i64::from(self.roll_worth(from.0, value));
        if need <= range {
            return Some(Vec::new());
        }
        let far = self.has(from, Rule::PassTimes);
        let s = far
            .filter(|s| need <= range * s.n)
            .or_else(|| self.has(from, Rule::PassAnywhere))?;
        Some(vec![s.by()])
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
            if self.has(f, Rule::DuelTwice).is_some() {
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
        if self.has(from, Rule::SkipFirstDuel).is_some() && !foes.is_empty() {
            foes.remove(0);
        }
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
            let first = self.has(from, Rule::SkipFirstDuel);
            let blind = self.has(from, Rule::SkipDuels);
            let blind = blind.filter(|s| self.var(from, s.id) != 0);
            for s in first.into_iter().chain(blind) {
                self.fire(from, s.id);
            }
        }
        for &f in &throw.foes {
            for rule in [Rule::WatchPasses, Rule::DuelTwice] {
                if let Some(s) = self.has(f, rule) {
                    self.fire(f, s.id);
                }
            }
        }
    }

    /// The rolls of one duel over a pass. It needs the higher one to win.
    fn duel(&mut self, throw: &Throw, foe: Who) -> Res<(u32, u32)> {
        self.dueled = true;
        let (from, to) = (throw.from, throw.to);
        let ours = self.die()?;
        let theirs = self.foe_die(foe)?;
        if ours > theirs {
            return Ok((ours, theirs));
        }
        // Another chance.
        let nerve = [from, to]
            .into_iter()
            .find_map(|w| self.has(w, Rule::RerollDuel));
        if let Some(s) = nerve {
            if self.may(s.who, s.id, "reroll your die?")? {
                self.fire(s.who, s.id);
                return Ok((self.die()?, theirs));
            }
        }
        Ok((ours, theirs))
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
            .find_map(|w| self.has(w, Rule::ReturnLostKey));
        if let Some(s) = saves {
            self.fire(s.who, s.id);
            self.news.push("but the key was saved".into());
        } else {
            self.lose_key(from)?;
        }
        if self.cell(foe).is_none() {
            return Ok(());
        }
        // What the foe gets.
        if let Some(s) = self.has(foe, Rule::PointsOnStop) {
            self.fire(foe, s.id);
            self.gain(foe, s.count())?;
        }
        if let Some(s) = self.has(foe, Rule::StopBansPass) {
            self.fire(foe, s.id);
            let end = self.next_turn(from.0);
            self.affect(Kind::NoPass, (from.0, TEAM), foe, s.id, end);
        }
        if let Some(s) = self.has(foe, Rule::StrikeReceiver) {
            if self.is_lone(to) {
                self.fire(foe, s.id);
                self.strike(to)?;
            }
        }
        if let Some(s) = self.has(foe, Rule::TeamMoveOnStop) {
            self.fire(foe, s.id);
            self.offer_any(s.by(), s.n, true)?;
        }
        if let Some(s) = self.has(to, Rule::StrikeInterceptor) {
            self.fire(to, s.id);
            self.strike(foe)?;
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
        self.take_key(to);
        if let Some(s) = self.has(to, Rule::ShieldOnCatch) {
            self.fire(to, s.id);
            self.shield(to, s.id);
        }
        let turn = from.0 == self.turn;
        if let Some(s) = self.has(from, Rule::RollOnPass).filter(|_| turn) {
            self.fire(from, s.id);
            self.extra.push(false);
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
