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
    /// Points each ally pays for more reach.
    price: Option<(Who, u32)>,
}

impl Throw {
    /// true if it only travels some squares.
    pub fn is_short(&self, reach: usize) -> bool {
        self.reach <= reach
    }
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
        if self.own(from, 377) || self.own(to, 395) || self.own(to, 60) || self.has_key(to) {
            return None;
        }
        let ways = [false, true].into_iter();
        ways.filter_map(|back| self.throw(from, to, value, back))
            .min_by_key(|t| (t.price.is_some(), t.foes.len()))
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
        if reach == 0 || self.under(Kind::NoPass, from) {
            return None;
        }
        let crossed = self.between(at, reach, back);
        if self.is_banned(from, end, &crossed) {
            return None;
        }
        let (used, price) = self.pass_range(from, to, value, back, reach, &crossed)?;
        let mut throw = Throw {
            from,
            to,
            back,
            reach,
            foes: Vec::new(),
            value,
            used,
            price,
        };
        throw.foes = self.duelists(&throw, at, end, &crossed);
        Some(throw)
    }

    /// true if a foe's ability forbids a pass.
    fn is_banned(&self, from: Who, end: usize, crossed: &[usize]) -> bool {
        let token = |id: u16, cells: &[usize]| {
            self.tokens
                .iter()
                .any(|t| t.ability == id && t.by.0 != from.0 && cells.contains(&t.cell))
        };
        // No pass at all goes through the fog.
        if self
            .tokens
            .iter()
            .any(|t| t.ability == 947 && crossed.contains(&t.cell))
        {
            return true;
        }
        if self.is_proof(from) {
            return false;
        }
        let foe = |id: u16, test: &dyn Fn(Who, usize) -> bool| {
            self.on(id)
                .iter()
                .any(|&w| w.0 != from.0 && self.cell(w).is_some_and(|c| test(w, c)))
        };
        foe(624, &|w, _| self.next_to(w, from))
            || foe(635, &|w, _| self.near(w, from, 3))
            || foe(608, &|w, _| self.near_cell(w, end, 2))
            || foe(610, &|w, c| crossed.contains(&c) && !self.on_safe(w))
            || foe(319, &|w, c| crossed.contains(&c) && self.in_barrier(w))
            || foe(797, &|w, c| {
                crossed.contains(&c)
                    && self
                        .barrier_on(c)
                        .is_some_and(|b| b.iter().any(|&p| p != w && self.is_loaded(p)))
            })
            || foe(905, &|w, _| {
                self.on_safe(w)
                    && crossed
                        .iter()
                        .any(|&x| self.near_cell(w, x, 1) && self.cell(w) != Some(x))
            })
            || token(871, &[end])
    }

    /// The abilities a pass needs to get that far, and what they cost, or `None`
    /// if it cannot.
    #[allow(clippy::type_complexity)]
    fn pass_range(
        &self,
        from: Who,
        to: Who,
        value: u32,
        back: bool,
        reach: usize,
        crossed: &[usize],
    ) -> Option<(Vec<(Who, u16)>, Option<(Who, u32)>)> {
        let mut used = Vec::new();
        let team = |id: u16| {
            let mut pawns = self.any(id);
            pawns.retain(|w| w.0 == from.0);
            pawns
        };
        if self.has(from, 539) && back {
            return None;
        }
        let mut need = reach as i64;
        if !self.is_proof(from) {
            for w in self.on(609) {
                if w.0 != from.0 && self.cell(w).is_some_and(|c| crossed.contains(&c)) {
                    need += 2;
                }
            }
        }
        if self.has(from, 537) {
            let skipped = crossed
                .iter()
                .filter(|&&c| !self.on_cell(c).is_empty())
                .count();
            if skipped > 0 {
                need -= skipped as i64;
                used.push((from, 537));
            }
        }
        let mut range = i64::from(self.roll_worth(from.0, value));
        if need <= range {
            return Some((used, None));
        }
        // Each one only counts if it is needed.
        for (id, when, worth) in [
            (97, value == AGAIN_ROLL, 12),
            (548, true, range * 2),
            (539, !back, range * 2),
            (550, back, range * 2),
            (551, value == 1, 6),
        ] {
            if when && worth > range && need > range && self.has(from, id) {
                range = worth;
                used.push((from, id));
            }
        }
        let foes_far = self.foes_near(from, 6).is_empty();
        let starts = self.cell(from).is_some_and(|c| self.is_start(c));
        for (w, id, when, k) in [
            (from, 533, true, 2),
            (from, 467, true, 2),
            (from, 309, self.on_safe(from), 2),
            (from, 832, foes_far, 2),
            (from, 896, starts, 2),
            (to, 549, true, 2),
            (to, 849, self.is_first(to), 2),
            (
                to,
                748,
                self.points(to) >= 5,
                i64::from(self.points(to) / 5),
            ),
        ] {
            if when && need > range && self.has(w, id) {
                range += self.amp(w, k);
                used.push((w, id));
            }
        }
        range += i64::from(self.memory.pass_reach);
        for (id, k) in [(546, 2), (699, 1), (796, 1)] {
            for w in team(id) {
                let works = match id {
                    546 => w != to && self.near(w, to, 2),
                    699 => self.inside(w),
                    _ => self.points(to) > 0 && self.near(w, to, 6),
                };
                if works && need > range {
                    range += self.amp(w, k);
                    used.push((w, id));
                }
            }
        }
        if need <= range {
            return Some((used, None));
        }
        let gap = |a: Who| Some(self.gap(self.cell(from)?, self.cell(a)?));
        let others = self
            .allies(from)
            .into_iter()
            .filter(|&a| !self.with(a, from));
        let nearest = others.min_by_key(|&a| gap(a)).and_then(gap) == gap(to);
        for (w, id, when) in [
            (
                from,
                541,
                self.on_safe(from) && self.on_safe(to) && reach <= 12,
            ),
            (from, 542, value == 1 && nearest),
            (to, 547, reach <= 6),
            (from, 538, true),
        ] {
            if when && self.has(w, id) {
                used.push((w, id));
                return Some((used, None));
            }
        }
        // An ally pays for the squares that are missing.
        let missing = u32::try_from(need - range).ok()?;
        if self.has(from, 540) && missing <= 3 {
            let mut rich = self.allies(from);
            rich.retain(|&a| self.points(a) >= missing * 2);
            if let Some(&ally) = rich.first() {
                used.push((from, 540));
                return Some((used, Some((ally, missing * 2))));
            }
        }
        None
    }

    /// The foes that duel a pass, in order, some of them twice.
    fn duelists(&self, throw: &Throw, at: usize, end: usize, crossed: &[usize]) -> Vec<Who> {
        let (from, to) = (throw.from, throw.to);
        let proof = self.is_proof(from);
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
            if place.is_none() && !proof {
                if self.has(f, 599) {
                    place = watched(1);
                }
                if self.has(f, 853) && self.is_rear(f) {
                    place = place.or(watched(2));
                }
                if self.has(f, 628) && cell == end {
                    place = Some(throw.reach);
                }
            }
            let Some(place) = place else { continue };
            foes.push((place, f));
            let twice = !proof && (self.has(f, 600) || self.var(f, 787) == 1);
            if twice {
                foes.push((place, f));
            }
        }
        if !proof {
            // Those who join a duel nearby, and the towers.
            for w in self.on(634) {
                let close = foes
                    .iter()
                    .find(|(_, f)| f.0 == w.0 && self.near(w, *f, 3))
                    .copied();
                if let (Some((place, _)), true) = (close, w.0 != from.0) {
                    if !foes.iter().any(|&(_, f)| f == w) {
                        foes.push((place, w));
                    }
                }
            }
            for t in &self.tokens {
                if t.ability == 937 && t.by.0 != from.0 && crossed.contains(&t.cell) {
                    foes.push((far(t.cell), t.by));
                }
            }
        }
        foes.sort_unstable();
        let mut foes: Vec<Who> = foes.into_iter().map(|(_, f)| f).collect();
        // Those who let it go.
        if self.memory.clear_pass || self.has(from, 595) && self.var(from, 595) == self.code(to) {
            return Vec::new();
        }
        if (self.has(from, 572) && throw.reach == 2)
            || (self.has(from, 580) && throw.back && throw.reach <= 3)
        {
            return Vec::new();
        }
        let team = self.team_on(from.0);
        let screen = self.has(from, 583);
        let covered = self.has(from, 576);
        let safe = self.has(from, 567);
        foes.retain(|&f| {
            let diplomat = team
                .iter()
                .any(|&w| self.has(w, 304) && self.with(w, f) && self.on_safe(f));
            let crossfire = self.on(877).iter().any(|&w| {
                w.0 == from.0
                    && self.near(w, from, 6)
                    && self.cell(f).is_some_and(|c| {
                        self.cell(w)
                            .is_some_and(|x| self.gap(x, c) + self.gap(c, at) == self.gap(x, at))
                    })
            });
            !(diplomat
                || crossfire
                || (safe && self.on_safe(f))
                || (screen && team.iter().any(|&w| self.with(w, f)))
                || (covered && team.iter().any(|&w| self.next_to(w, f))))
        });
        if self.has(from, 327) {
            // One duel for each barrier.
            let mut cells = Vec::new();
            foes.retain(|&f| {
                let cell = self.cell(f);
                let barrier = self.in_barrier(f);
                let seen = barrier && cells.contains(&cell);
                cells.push(cell);
                !seen
            });
        }
        if self.has(from, 566) && throw.reach < 5 {
            foes = foes.last().copied().into_iter().collect();
        }
        let approach = self.has(to, 667) && self.near_cell(to, self.gate(to.0), 6);
        for skips in [self.has(from, 556), approach] {
            if skips && !foes.is_empty() {
                foes.remove(0);
            }
        }
        let light = self
            .on(894)
            .iter()
            .any(|&w| w.0 == from.0 && self.on_safe(w) && self.near_cell(w, end, 2));
        if light {
            foes.pop();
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
        if let Some((ally, points)) = throw.price {
            self.pay(ally, points);
        }
        if from.0 == self.turn {
            self.last_used = Some(to.1);
            self.memory.used.insert(from.1);
        }
        self.news
            .push(format!("passed the key to pawn {}", self.name(to)));
        self.memory.passes += 1;
        if self.has(from, 518)
            && !throw.foes.is_empty()
            && self.may(from, 518, "reroll this pass?")?
        {
            self.fire(from, 518);
            let value = self.die()?;
            if let Some(again) = self.throw_from(from, to, value) {
                throw = again;
            } else {
                self.news.push(format!("rolled {value}, too short to pass"));
                return Ok(());
            }
        }
        for w in self.on(611) {
            if w.0 != from.0 {
                self.offer((w, 611), w, 1)?;
            }
        }
        if let Some(again) = self.throw_from(from, to, throw.value) {
            throw.foes = again.foes;
        }
        let mut bet = false;
        if self.has(from, 532) && !throw.foes.is_empty() {
            bet = self.may(from, 532, "bet on this pass?")?;
            if bet {
                self.fire(from, 532);
            }
        }
        if self.has(from, 584)
            && !throw.foes.is_empty()
            && self.may(from, 584, "make it a perfect pass?")?
        {
            self.fire(from, 584);
            throw.foes.clear();
        }
        self.credit_skips(&throw)?;
        self.memory.clear_pass = false;
        self.set(from, 595, 0);
        let mut won = 0;
        let mut skip = false;
        let mut six = false;
        let duels = throw.foes.len();
        for (i, foe) in throw.foes.clone().into_iter().enumerate() {
            if std::mem::take(&mut skip)
                || self.at_home(foe) && self.tokens.iter().all(|t| t.by != foe)
            {
                continue;
            }
            if self.has(from, 568) && self.points(foe) > 0 {
                self.fire(from, 568);
                if !self.may(foe, 568, "give up 1 point to duel this pass?")? {
                    continue;
                }
                self.pay(foe, 1);
            }
            if self.has(to, 770)
                && self.points(to) >= 4
                && self.may(to, 770, "pay 4 points to skip a duel?")?
            {
                self.fire(to, 770);
                self.pay(to, 4);
                continue;
            }
            if self.has(foe, 633) && self.may(foe, 633, "go home to stop this pass?")? {
                self.fire(foe, 633);
                self.send_home(foe);
                return Ok(());
            }
            if self.memory.won_duel {
                self.memory.won_duel = false;
                won += 1;
                continue;
            }
            let duel = self.duel(&throw, foe, i, duels, won)?;
            six |= duel.0 == AGAIN_ROLL;
            let margin = i64::from(duel.1) - i64::from(duel.2);
            let (ours, theirs) = (duel.1, duel.2);
            let player = foe.0 + 1;
            if !duel.3 {
                self.news.push(format!(
                    "lost the duel {ours}–{theirs} to player {player}, who destroyed the key"
                ));
                return self.intercepted(&throw, foe, theirs, bet);
            }
            self.news.push(format!(
                "won the duel {ours}–{theirs} against player {player}"
            ));
            won += 1;
            self.won_duel(&throw, foe, margin, won, &mut skip)?;
        }
        if six {
            for w in [from, to] {
                if self.has(w, 93) && from.0 == self.turn {
                    self.fire(w, 93);
                    self.extra.push(false);
                    break;
                }
            }
        }
        if bet && from.0 == self.turn {
            self.extra.push(false);
        }
        self.caught(&throw, won)
    }

    /// Notes the abilities that kept foes out of a pass.
    fn credit_skips(&mut self, throw: &Throw) -> Res {
        let (from, to) = (throw.from, throw.to);
        let Some(at) = self.cell(from) else {
            return Ok(());
        };
        let crossed = self.between(at, throw.reach, throw.back);
        let foes: Vec<Who> = crossed
            .iter()
            .flat_map(|&c| self.on_cell(c))
            .filter(|f| f.0 != from.0)
            .collect();
        if foes.len() > throw.foes.len() {
            for id in [327, 556, 566, 567, 572, 576, 580, 583, 595] {
                if self.has(from, id) && (id != 595 || self.var(from, 595) != 0) {
                    self.fire(from, id);
                }
            }
            if self.has(to, 667) {
                self.fire(to, 667);
            }
            for id in [304, 877, 894] {
                for w in self.on(id) {
                    if w.0 == from.0 {
                        self.fire(w, id);
                    }
                }
            }
            if self.memory.clear_pass {
                for w in self.goal(717) {
                    self.fire(w, 717);
                }
            }
        }
        for &f in &throw.foes {
            for id in [599, 600, 628, 634, 787, 853] {
                if self.has(f, id) && (id != 787 || self.var(f, 787) == 1) {
                    self.fire(f, id);
                }
            }
            self.set(f, 787, 0);
        }
        for t in self.tokens.clone() {
            if t.ability == 937 && throw.foes.contains(&t.by) {
                self.fire(t.by, 937);
            }
        }
        Ok(())
    }

    /// What an ability adds to every duel roll of a pawn.
    fn duel_edge(&mut self, who: Who) -> i64 {
        let mut edge = 0;
        let mates = self.on(590);
        for w in mates {
            if w.0 == who.0 && self.with(w, who) {
                self.fire(w, 590);
                edge += 1;
            }
        }
        if self.has(who, 589) && !self.team_key(who.0) {
            self.fire(who, 589);
            edge += 1;
        }
        for w in self.any(930) {
            if w.0 == who.0 && self.foe_finishing(who.0) {
                self.fire(w, 930);
                edge += 1;
            }
        }
        for t in self.tokens.clone() {
            if t.ability == 940 && t.by.0 == who.0 && self.near_cell(who, t.cell, 3) {
                self.fire(t.by, 940);
                edge += 1;
            }
        }
        edge
    }

    /// One duel over a pass: the die as it fell, both rolls, and whether the
    /// pass wins.
    fn duel(
        &mut self,
        throw: &Throw,
        foe: Who,
        i: usize,
        duels: usize,
        won: u32,
    ) -> Res<(u32, u32, u32, bool)> {
        self.dueled = true;
        let (from, to) = (throw.from, throw.to);
        let mut ours = None;
        for w in [from, to] {
            if self.has(w, 593) && self.may(w, 593, "choose this duel roll?")? {
                self.fire(w, 593);
                ours = Some(6);
                break;
            }
        }
        for w in self.on(91) {
            if ours.is_none()
                && w.0 == from.0
                && self.var(w, 91) == 1
                && self.may(w, 91, "use the 6 you kept?")?
            {
                self.fire(w, 91);
                self.set(w, 91, 0);
                ours = Some(6);
            }
        }
        if ours.is_none() && self.has(to, 557) && self.may(to, 557, "count your roll as 4?")? {
            self.fire(to, 557);
            ours = Some(4);
        }
        if ours.is_none() && (self.has(from, 558) || self.has(foe, 625)) && throw.value > 0 {
            let w = if self.has(from, 558) {
                (from, 558)
            } else {
                (foe, 625)
            };
            self.fire(w.0, w.1);
            ours = Some(throw.value);
        }
        let fixed = ours.is_some();
        let mut ours = match ours {
            Some(n) => n,
            None if i == 0 && self.has(from, 555) => {
                self.fire(from, 555);
                self.die()?.max(self.die()?)
            }
            None => self.die()?,
        };
        let mut theirs = self.foe_die(throw, foe, i + 1 == duels)?;
        let mut again = true;
        loop {
            let (a, b) = self.duel_total(throw, foe, ours, theirs, won)?;
            let wins = match a.cmp(&b) {
                std::cmp::Ordering::Greater => true,
                std::cmp::Ordering::Less => false,
                std::cmp::Ordering::Equal => {
                    let redo = [from, to, foe].into_iter().find(|&w| self.has(w, 592));
                    if let (Some(w), true) = (redo, again && !fixed) {
                        self.fire(w, 592);
                        (ours, theirs) = (self.die()?, self.die()?);
                        continue;
                    }
                    self.wins_ties(throw, foe)
                }
            };
            // Another chance, once for each side.
            if !again {
                return Ok((ours, a, b, wins));
            }
            again = false;
            if wins {
                let mut retry = [(foe, 598), (foe, 615)]
                    .into_iter()
                    .find(|&(w, id)| self.has(w, id) && (id == 598 || a == b + 1));
                for w in self.on(783) {
                    if retry.is_none()
                        && w.0 == foe.0
                        && self.points(w) >= 3
                        && self.may(w, 783, "pay 3 points to make them reroll?")?
                    {
                        self.pay(w, 3);
                        self.fire(w, 783);
                        retry = Some((w, 0));
                    }
                }
                if let Some((w, id)) = retry {
                    if id == 0 {
                        ours = self.die()?;
                        continue;
                    }
                    if self.may(w, id, "reroll your die?")? {
                        self.fire(w, id);
                        theirs = self.die()?;
                        continue;
                    }
                }
            } else {
                let coach = self.goal(725).into_iter().find(|w| w.0 == from.0);
                let mut retry: Vec<(Who, u16)> = vec![(from, 554), (to, 554)];
                retry.retain(|&(w, id)| self.has(w, id));
                if a + 1 == b && self.has(from, 579) {
                    retry.push((from, 579));
                }
                // Once per turn, by hand: it has no limit of its own.
                let turn = i64::from(self.turns.iter().sum::<u32>());
                if let Some(w) = coach.filter(|&w| self.var(w, 725) != turn) {
                    retry.push((w, 725));
                }
                if self.has(from, 562)
                    && theirs > ours
                    && self.may(from, 562, "swap the two dice?")?
                {
                    self.fire(from, 562);
                    std::mem::swap(&mut ours, &mut theirs);
                    continue;
                }
                if let Some(&(w, id)) = retry.first() {
                    if self.may(w, id, "reroll your die?")? {
                        self.fire(w, id);
                        if id == 725 {
                            self.set(w, 725, turn);
                        }
                        ours = self.die()?;
                        if id == 579 {
                            theirs = self.die()?;
                        }
                        continue;
                    }
                }
            }
            return Ok((ours, a, b, wins));
        }
    }

    fn foe_die(&mut self, throw: &Throw, foe: Who, last: bool) -> Res<u32> {
        if self.has(foe, 601) && self.may(foe, 601, "count your roll as 4?")? {
            self.fire(foe, 601);
            return Ok(4);
        }
        let shoulder = self.allies(foe).iter().any(|&a| self.next_to(a, foe));
        let two = [(597, true), (759, !self.is_loaded(foe)), (835, shoulder)]
            .into_iter()
            .find(|&(id, when)| when && self.has(foe, id));
        let mut roll = if let Some((id, _)) = two {
            self.fire(foe, id);
            self.die()?.max(self.die()?)
        } else if last && self.has(throw.to, 573) {
            self.fire(throw.to, 573);
            self.die()?.min(self.die()?)
        } else {
            self.die()?
        };
        if roll == 6 && self.has(throw.to, 571) {
            self.fire(throw.to, 571);
            roll = self.die()?;
        }
        Ok(roll)
    }

    /// Both rolls of a duel with all that adds to them.
    fn duel_total(
        &mut self,
        throw: &Throw,
        foe: Who,
        ours: u32,
        theirs: u32,
        won: u32,
    ) -> Res<(u32, u32)> {
        let (from, to) = (throw.from, throw.to);
        let (mut a, mut b) = (i64::from(ours), i64::from(theirs));
        for w in [from, to] {
            if a < 3 && self.has(w, 588) {
                self.fire(w, 588);
                a = 3;
            }
        }
        if b < 3 && self.has(foe, 588) {
            self.fire(foe, 588);
            b = 3;
        }
        if b > 4 && self.has(from, 578) {
            self.fire(from, 578);
            b = 4;
        }
        let Some(at) = self.cell(from) else {
            return Ok((a.max(0) as u32, b.max(0) as u32));
        };
        let crossed = self.between(at, throw.reach, throw.back);
        let escorts = self
            .allies(from)
            .iter()
            .filter(|&&p| self.cell(p).is_some_and(|c| crossed.contains(&c)))
            .count();
        let spare = i64::from(throw.value)
            .saturating_sub(throw.reach as i64)
            .max(0);
        for (id, k) in [
            (561, escorts.min(2) as i64),
            (563, spare),
            (575, self.homebodies(from.0).len().min(2) as i64),
            (577, i64::from(won)),
            (591, i64::from(throw.foes.len() >= 3)),
        ] {
            if k > 0 && self.has(from, id) {
                self.fire(from, id);
                a += self.amp(from, k);
            }
        }
        a += self.duel_edge(from);
        for w in self.on(632) {
            if w.0 != from.0 && self.near(w, from, 3) && !self.is_proof(from) {
                self.fire(w, 632);
                a -= 1;
            }
        }
        // Paid for, if it helps.
        if a <= b && self.has(from, 559) {
            let mut rich = self.allies(from);
            rich.retain(|&p| self.points(p) >= 2);
            for _ in 0..2 {
                rich.retain(|&p| self.points(p) >= 2);
                if a > b {
                    break;
                }
                let Some(p) = self.pick(from, 559, "who pays 2 points for 1 more?", &rich, true)?
                else {
                    break;
                };
                self.fire(from, 559);
                self.pay(p, 2);
                a += 1;
            }
        }
        for w in self.on(778) {
            let (ours, behind) = (w.0 == from.0, a <= b);
            let helps = if ours {
                behind
            } else {
                w.0 == foe.0 && !behind
            };
            if helps && self.points(w) >= 2 && self.may(w, 778, "pay 2 points for 1 more?")? {
                self.fire(w, 778);
                self.pay(w, 2);
                *(if ours { &mut a } else { &mut b }) += 1;
            }
        }
        if self.has(from, 586) {
            self.fire(from, 586);
        } else {
            let beside = self.foes(foe.0).iter().any(|&f| self.next_to(f, foe));
            for (id, when) in [(596, true), (844, beside), (895, self.on_safe(foe))] {
                if when && self.has(foe, id) {
                    self.fire(foe, id);
                    b += self.amp(foe, 1);
                }
            }
            if let Some(e) = self.effect(Kind::Strong, foe).copied() {
                self.fire(e.by, e.ability);
                b += 1;
            }
            for w in self.hall(697) {
                if w.0 == foe.0 {
                    self.fire(w, 697);
                    b += 1;
                }
            }
            for w in self.on(795) {
                if w.0 == foe.0 && w != foe && self.is_loaded(foe) && self.near(w, foe, 3) {
                    self.fire(w, 795);
                    b += 1;
                }
            }
            b += self.duel_edge(foe);
        }
        for w in self.on(631) {
            if w.0 != foe.0 && self.next_to(w, foe) && !self.is_proof(foe) {
                self.fire(w, 631);
                b -= 1;
            }
        }
        Ok((a.max(0) as u32, b.max(0) as u32))
    }

    /// Whether the pass wins the ties of a duel.
    fn wins_ties(&mut self, throw: &Throw, foe: Who) -> bool {
        let (from, to) = (throw.from, throw.to);
        let legend = self.goal(723).into_iter().find(|w| w.0 == foe.0);
        let mut why = None;
        let far = self.allies_near(to, 6).is_empty();
        for (w, id, when) in [
            (from, 553, true),
            (to, 553, true),
            (from, 585, self.on_safe(to)),
            (to, 743, self.points(to) > 0),
            (to, 833, far),
            (from, 594, self.var(from, 594) == self.code(to)),
            (to, 594, self.var(to, 594) == self.code(from)),
        ] {
            if when && why.is_none() && self.has(w, id) {
                why = Some((w, id));
            }
        }
        for id in [696, 737, 884] {
            for w in self.any(id) {
                let works = match id {
                    696 => self.inside(w),
                    737 => self.at_goal(w),
                    _ => self.is_last(w.0),
                };
                if w.0 == from.0 && works && why.is_none() {
                    why = Some((w, id));
                }
            }
        }
        match (why, legend) {
            (Some(_), Some(w)) => {
                self.fire(w, 723);
                false
            }
            (Some((w, id)), None) => {
                self.fire(w, id);
                true
            }
            (None, _) => false,
        }
    }

    /// What winning a duel does to the foe.
    fn won_duel(&mut self, throw: &Throw, foe: Who, margin: i64, won: u32, skip: &mut bool) -> Res {
        let (from, to) = (throw.from, throw.to);
        if self.has(to, 574) && won <= 2 {
            self.fire(to, 574);
            // The key is on its way, so they wait.
            self.set(to, 574, self.var(to, 574) + 1);
        }
        if self.has(from, 569) && margin >= 3 {
            self.fire(from, 569);
            *skip = true;
        }
        if self.cell(foe).is_none() {
            return Ok(());
        }
        if self.has(from, 564) && self.points(foe) > 0 {
            self.fire(from, 564);
            self.lose((from, 564), foe, 2)?;
        }
        if self.has(from, 570) {
            self.stun(from, 570, foe)?;
        }
        if self.has(from, 560) {
            self.fire(from, 560);
            self.hop((from, 560), foe, -2, false)?;
        }
        if self.has(foe, 622) {
            self.offer((foe, 622), foe, 1)?;
        }
        if self.has(from, 565) && self.is_lone(foe) && !self.is_loaded(foe) {
            self.fire(from, 565);
            self.strike(from, 565, foe)?;
        }
        Ok(())
    }

    /// A foe intercepts the pass.
    fn intercepted(&mut self, throw: &Throw, foe: Who, roll: u32, bet: bool) -> Res {
        let (from, to) = (throw.from, throw.to);
        self.set(to, 574, 0);
        let team = from.0;
        let end = self.cell(to);
        let mut saved = false;
        if self.has(to, 582) {
            self.fire(to, 582);
            saved = self.die()? >= 5;
        }
        if !saved && self.has(to, 587) {
            self.fire(to, 587);
            self.send_home(to);
            saved = true;
        }
        for w in [from, to] {
            if !saved && self.has(w, 492) {
                self.fire(w, 492);
                saved = true;
            }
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
            self.lose_key(from, Some(foe), roll)?;
        }
        if bet {
            self.send_home(from);
        }
        // What it does to the foe.
        if self.has(from, 627) && self.points(foe) > 0 {
            self.fire(from, 627);
            let n = self.points(foe);
            self.lose((from, 627), foe, n)?;
        }
        if self.has(to, 581) && self.cell(foe).is_some() {
            self.fire(to, 581);
            self.strike(to, 581, foe)?;
        }
        if self.cell(foe).is_none() {
            return Ok(());
        }
        // What the foe gets.
        let has = |game: &Self, id: u16| game.has(foe, id);
        if has(self, 603) {
            self.fire(foe, 603);
            self.gain((foe, 603), foe, 5)?;
        }
        if has(self, 614) && self.points(foe) >= 10 {
            self.fire(foe, 614);
            self.gain((foe, 614), foe, KEY_POINTS)?;
        }
        if has(self, 606) {
            self.fire(foe, 606);
            self.shield(foe, 606);
        }
        if has(self, 618) {
            self.affect(Kind::Strong, foe, foe, 618, End::Start(foe.0));
            self.fire(foe, 618);
        }
        if has(self, 620) {
            self.set(foe, 620, 1);
        }
        if let (true, Some(cell)) = (has(self, 621), self.cell(foe)) {
            self.fire(foe, 621);
            self.mark(foe, 621, cell, 5, None);
        }
        if has(self, 605) {
            self.fire(foe, 605);
            let end = self.next_turn(team);
            self.affect(Kind::NoPass, (team, TEAM), foe, 605, end);
        }
        if has(self, 617) {
            for p in self.team_on(team) {
                if self.points(p) > 0 && self.near(p, foe, 6) {
                    self.fire(foe, 617);
                    self.lose((foe, 617), p, 1)?;
                }
            }
        }
        if has(self, 626) && self.cell(from).is_some() {
            self.stun(foe, 626, from)?;
        }
        if has(self, 613) && self.cell(to).is_some() {
            self.fire(foe, 613);
            self.hop((foe, 613), to, -2, false)?;
        }
        if has(self, 604) && self.is_lone(to) {
            self.fire(foe, 604);
            self.strike(foe, 604, to)?;
            self.offer_any((foe, 604), 20, true)?;
        }
        if has(self, 630)
            && self.cell(from).is_some()
            && self.may(foe, 630, "send the thrower home?")?
        {
            self.fire(foe, 630);
            self.strike(foe, 630, from)?;
        }
        if has(self, 619)
            && self.cell(from).is_some()
            && self.may(foe, 619, "swap places with the thrower?")?
        {
            self.fire(foe, 619);
            self.swap_places(foe, 619, foe, from)?;
        }
        if let (true, Some(end)) = (has(self, 629), end) {
            if self.has_room(foe, end) && self.may(foe, 629, "move to where the pass was going?")? {
                self.fire(foe, 629);
                self.jump(foe, end, false)?;
            }
        }
        if has(self, 616) && self.cell(to).is_some() {
            let steps = self.toward(foe, to) * 3;
            if steps != 0 {
                self.offer((foe, 616), foe, steps)?;
            }
        }
        if has(self, 607) {
            let mut homebodies = self.homebodies(foe.0);
            homebodies.retain(|&p| self.can_exit(p));
            if let Some(p) = self.pick(foe, 607, "who comes out?", &homebodies, false)? {
                self.fire(foe, 607);
                self.come_out(p, false)?;
            }
        }
        if has(self, 602) {
            self.fire(foe, 602);
            self.offer_any((foe, 602), 10, true)?;
        }
        Ok(())
    }

    /// The pass gets to its target.
    fn caught(&mut self, throw: &Throw, won: u32) -> Res {
        let (from, to) = (throw.from, throw.to);
        let Some(at) = self.cell(from) else {
            return Ok(());
        };
        let crossed = self.between(at, throw.reach, throw.back);
        let foes: Vec<Who> = crossed
            .iter()
            .flat_map(|&c| self.on_cell(c))
            .filter(|f| f.0 != from.0)
            .collect();
        let mine = from.0 == self.turn;
        self.pawn_mut(from).has_key = false;
        self.set(from, 379, 0);
        let wins = self.var(to, 574);
        if wins > 0 {
            // They would not make it a key, since it has one.
            self.set(to, 574, 0);
            self.pawn_mut(to).points = (self.points(to) + wins as u32).min(KEY_POINTS - 1);
        }
        self.take_key(to)?;
        for f in foes.iter().copied() {
            if self.has(f, 612) {
                self.stun(f, 612, to)?;
            }
            if self.has(f, 623) {
                self.fire(f, 623);
                self.gain((f, 623), f, 2)?;
            }
        }
        if self.has(from, 545) {
            for &f in &foes {
                if self.is_lone(f) {
                    self.fire(from, 545);
                    self.hop((from, 545), f, -1, false)?;
                }
            }
        }
        if self.has(from, 529) && self.may(from, 529, "protect the new carrier?")? {
            self.fire(from, 529);
            self.shield(to, 529);
        }
        if self.has(to, 523) {
            self.fire(to, 523);
            self.shield(to, 523);
        }
        // The key is with another pawn, so these only wait for the next one.
        for (w, id, when) in [(to, 513, true), (from, 543, throw.reach >= 5)] {
            if when && self.has(w, id) && self.points(from) < KEY_POINTS - 1 {
                self.fire(w, id);
                self.pawn_mut(from).points = (self.points(from) + 2).min(KEY_POINTS - 1);
            }
        }
        if mine {
            for (id, when) in [(515, foes.is_empty()), (528, true)] {
                if when && self.has(from, id) {
                    self.fire(from, id);
                    self.extra.push(false);
                }
            }
        }
        if self.has(from, 524) && won >= 2 {
            self.fire(from, 524);
            self.offer_any((from, 524), 10, true)?;
        }
        if self.has(to, 525) {
            let mut near = self.foes_near(to, 1);
            near.retain(|&f| self.is_lone(f));
            if let Some(f) = self.pick(to, 525, "capture which foe?", &near, true)? {
                self.fire(to, 525);
                self.strike(to, 525, f)?;
            }
        }
        if self.has(from, 530) {
            let mut others = self.allies(from);
            others.retain(|&a| self.can_hop(a, 2));
            if let Some(a) = self.pick(from, 530, "who moves 2?", &others, true)? {
                self.fire(from, 530);
                self.hop((from, 530), a, 2, false)?;
            }
        }
        if self.has(from, 544) && throw.back {
            self.offer((from, 544), from, throw.reach as i64)?;
        }
        let spare = i64::from(throw.value) - throw.reach as i64;
        if self.has(from, 517) && spare > 0 {
            self.offer((from, 517), from, spare)?;
        }
        for w in self.on(891) {
            if w.0 != from.0 && self.near(w, to, 6) {
                let step = self.toward(w, to);
                if step != 0 {
                    self.offer((w, 891), w, step)?;
                }
            }
        }
        if self.has(to, 522) {
            self.offer((to, 522), to, 2)?;
        }
        // It goes on.
        if self.has_key(to) && self.has(to, 552) && throw.reach <= 6 {
            let mut next = self.allies(to);
            next.retain(|&a| self.ahead(to, a) == Some(throw.reach));
            if let Some(a) = self.pick(to, 552, "bounce the key on?", &next, true)? {
                if let Some(again) = self.throw(to, a, throw.reach as u32, false) {
                    self.fire(to, 552);
                    return self.throw_key(again);
                }
            }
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
