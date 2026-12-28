//! Banking points, giving them, and building, giving and losing the key.

use super::*;

impl Match {
    /// The points that make a pawn the carrier.
    pub fn key_cost(&self, who: Who) -> u32 {
        let team = who.0;
        let cheapest = self
            .has(who, Rule::KeyCost)
            .into_iter()
            .chain(
                self.ours_on(team, Rule::KeyCostHere)
                    .filter(|s| self.with(s.who, who)),
            )
            .chain(self.ours(team, Rule::TeamKeyCost))
            .map(Source::count)
            .chain(self.next_cost[team])
            .min()
            .unwrap_or(KEY_POINTS);
        let stalls = self.any(Rule::FoeLastKeyCost).into_iter();
        let stall = stalls
            .filter(|s| s.who.0 != team && self.is_finishing(team))
            .map(Source::count)
            .max();
        cheapest + self.surcharge[team] + stall.unwrap_or(0)
    }

    /// What lets a pawn hold points while its team has a key.
    fn side_savings(&self, who: Who) -> Option<Source> {
        self.has(who, Rule::TwinKey).or_else(|| {
            let carrier = self.carrier_of(who.0).filter(|&c| c != who)?;
            self.has(carrier, Rule::BankBesideKey)
        })
    }

    /// The most points a pawn can hold where it is. Before its first lap is
    /// done they cannot be enough for the key.
    fn room(&self, who: Who) -> u32 {
        let most = self.room_after_lap(who);
        if self.waits_for_lap(who) {
            most.min(self.key_cost(who) - 1)
        } else {
            most
        }
    }

    /// true for a pawn on the track that cannot build the key until it has done
    /// a full lap.
    pub fn waits_for_lap(&self, who: Who) -> bool {
        self.cell(who).is_some() && !self.has_lapped(who)
    }

    fn room_after_lap(&self, who: Who) -> u32 {
        if self.at_home(who) {
            let most = [Rule::BankAtHome, Rule::HomeVault].map(|rule| self.own(who, rule));
            return most
                .into_iter()
                .flatten()
                .map(Source::count)
                .max()
                .unwrap_or(0);
        }
        if self.cell(who).is_none() {
            return 0;
        }
        if self.team_key(who.0) {
            return self.side_savings(who).map_or(0, Source::count);
        }
        KEY_POINTS + 6
    }

    /// true if a foe's ability keeps a pawn from banking.
    fn bank_blocked(&self, who: Who) -> bool {
        if self.under(Kind::NoBank, who) {
            return true;
        }
        self.theirs_on(who.0, Rule::BanBankOnSafe)
            .any(|s| self.with(s.who, who) && self.on_safe(who))
            || self
                .theirs_on(who.0, Rule::BanBankNear)
                .any(|s| self.near(s.who, who, s.reach))
    }

    /// true if a roll can be banked on a pawn.
    pub(super) fn can_bank(&self, who: Who) -> bool {
        if self.is_bound(who, Only::Any) || self.has_key(who) {
            return false;
        }
        let home = self.at_home(who) && self.own(who, Rule::BankAtHome).is_some();
        let there = self.cell(who).is_some() || home;
        there
            && self.points(who) < self.room(who)
            && !(self.team_key(who.0) && self.cell(who).is_none())
            && !self.bank_blocked(who)
    }

    /// Spends a roll on points for a pawn.
    pub(super) fn bank(&mut self, who: Who, value: u32) -> Res {
        let worth = self.roll_worth(who.0, value);
        self.news
            .push(format!("banked {worth} on pawn {}", self.name(who)));
        let mut n = i64::from(worth);
        if let Some(s) = self.own(who, Rule::BankFlat) {
            self.fire(who, s.id);
            n = s.n;
        }
        if let Some(s) = self.side_savings(who).filter(|_| self.team_key(who.0)) {
            // A twin key is noted once it is built.
            if s.who != who {
                self.fire(s.who, s.id);
            }
        }
        if self.cell(who).is_some() {
            for s in self.all_own(who, Rule::BankMore) {
                n += s.n;
                self.fire(who, s.id);
            }
        }
        for s in self.ours(who.0, Rule::BankAfterLoss) {
            if self.var(s.who, s.id) == 1 {
                self.set(s.who, s.id, 0);
                self.fire(s.who, s.id);
                n += s.n;
            }
        }
        for t in self.tokens.clone() {
            let here = t.by.0 == who.0 && self.cell(who) == Some(t.cell);
            if let (Some(Marker::Bank(more)), true) = (t.marker(), here) {
                self.fire(t.by, t.ability);
                n += more;
            }
        }
        for s in self.theirs_on(who.0, Rule::TaxBank) {
            if self.near(s.who, who, s.reach) {
                self.fire(s.who, s.id);
                n -= s.n;
            }
        }
        for s in self.theirs_on(who.0, Rule::TitheBank) {
            if self.near(s.who, who, s.reach) && n >= s.n {
                self.fire(s.who, s.id);
                n -= s.n;
                self.gain(s.who, s.count())?;
            }
        }
        let mut n = n.max(0) as u32;
        if let Some(s) = self.own(who, Rule::BankSplit) {
            for _ in 0..s.n {
                let mut others = self.allies(who);
                others.retain(|&a| self.can_bank(a));
                if n < 2 || others.is_empty() {
                    break;
                }
                let Some(ally) = self.pick(who, s.id, "who else gets points?", &others, true)?
                else {
                    break;
                };
                let numbers: Vec<u32> = (1..n).collect();
                let part = self.pick_number(who, s.id, "how many?", &numbers)?;
                self.fire(who, s.id);
                n -= part;
                self.deposit(ally, part)?;
            }
        }
        if let Some(s) = self.own(who, Rule::BankAgain) {
            let bad: Vec<String> = (1..=s.n).map(|n| n.to_string()).collect();
            let text = format!("roll again to bank more? A {} loses both", bad.join(" or "));
            if self.may(who, s.id, &text)? {
                self.fire(who, s.id);
                let more = self.die()?;
                n = if more <= s.count() { 0 } else { n + more };
            }
        }
        let before = self.points(who);
        self.deposit(who, n)?;
        self.after_bank(who, before)
    }

    /// What follows a bank.
    fn after_bank(&mut self, who: Who, before: u32) -> Res {
        let points = self.points(who);
        if let Some(s) = self.has(who, Rule::MoveAfterBank) {
            self.offer(s.by(), who, s.n)?;
        }
        if let Some(s) = self.has(who, Rule::ShieldAfterBank) {
            self.fire(who, s.id);
            self.shield(who, s.id);
        }
        if let Some(s) = self.has(who, Rule::MoveAtPoints) {
            if points as usize >= s.reach && (before as usize) < s.reach {
                self.offer(s.by(), who, s.n)?;
            }
        }
        Ok(())
    }

    /// Gives points to a pawn on the track because of an ability. The normal
    /// banking rules apply.
    pub(super) fn gain(&mut self, who: Who, n: u32) -> Res {
        if self.cell(who).is_none() || self.has_key(who) || self.team_key(who.0) {
            return Ok(());
        }
        self.deposit(who, n)
    }

    /// Adds points to a pawn, up to the most it can hold, and builds the key if
    /// they are enough and it has done a full lap.
    pub(super) fn deposit(&mut self, who: Who, n: u32) -> Res {
        let room = self.room(who);
        let before = self.points(who);
        if n == 0 || before >= room {
            return Ok(());
        }
        let cost = self.key_cost(who);
        let total = before.saturating_add(n);
        let second = self.team_key(who.0) && self.has(who, Rule::TwinKey).is_none();
        let builds = self.cell(who).is_some() && !second && room >= cost;
        if total >= cost && builds {
            return self.forge(who);
        }
        let most = room.min(cost - 1);
        let points = total.min(most).max(before);
        self.pawn_mut(who).points = points;
        Ok(())
    }

    /// Makes a pawn the carrier.
    fn forge(&mut self, who: Who) -> Res {
        let team = who.0;
        if let Some(s) = self.has(who, Rule::TwinKey).filter(|_| self.team_key(team)) {
            self.fire(who, s.id);
        }
        let pawn = self.pawn_mut(who);
        pawn.points = 0;
        pawn.has_key = true;
        self.news.push("built the key".into());
        self.next_cost[team] = None;
        self.surcharge[team] = 0;
        self.spent
            .retain(|&(w, _), limit| w.0 != team || *limit != Limit::Key);
        let turn = team == self.turn;
        if let Some(s) = self.has(who, Rule::RollOnKey).filter(|_| turn) {
            self.fire(who, s.id);
            self.extra.push(false);
        }
        for s in self.theirs_on(team, Rule::ShutGateOnKey) {
            self.fire(s.who, s.id);
            let end = self.next_turn(team);
            self.affect(Kind::Shut, (team, TEAM), s.who, s.id, end);
            self.affect(Kind::Shut, (team, TEAM), s.who, s.id, End::Now);
        }
        for s in self.ours_on(team, Rule::MoveOnKey) {
            self.offer(s.by(), s.who, s.n)?;
        }
        let pass = self.has(who, Rule::PassOnKey);
        if let Some(s) = pass.filter(|_| turn && self.has_key(who)) {
            let value = self.logged_choice(who, s.id, "pass the key at once with a new roll?")?;
            if let Some(value) = value {
                self.offer_throw(who, value, s.id, None)?;
            }
        }
        self.key_at_gate(who)
    }

    /// Offers a new roll, and rolls it.
    fn logged_choice(&mut self, who: Who, id: u16, text: &str) -> Res<Option<u32>> {
        if !self.may(who, id, text)? {
            return Ok(None);
        }
        self.fire(who, id);
        self.die().map(Some)
    }

    /// A pawn that gets the key at its gate can go in at once.
    fn key_at_gate(&mut self, who: Who) -> Res {
        let at_gate = self.pawn(who).progress == Some(self.board.entry_steps());
        let ready = at_gate && self.has_lapped(who) && self.has_key(who);
        if let Some(s) = self.has(who, Rule::EnterOnKey).filter(|_| ready) {
            if self.can_hop(who, 1) {
                self.fire(who, s.id);
                self.hop(s.by(), who, 1, false)?;
            }
        }
        Ok(())
    }

    /// Changes the carrier, without anything else.
    pub(super) fn move_key(&mut self, from: Who, to: Who) -> Res {
        self.pawn_mut(from).has_key = false;
        self.take_key(to)
    }

    /// Gives a pawn a key that nobody has.
    pub(super) fn take_key(&mut self, who: Who) -> Res {
        self.pawn_mut(who).has_key = true;
        self.key_at_gate(who)
    }

    // Giving.

    /// Why a pawn can give points, or the key, to another one: the ability that
    /// makes it possible, 0 on the same square, or `None`.
    fn gift_by(&self, from: Who, to: Who, key: bool) -> Option<(Who, u16)> {
        if self.with(from, to) {
            return Some((from, 0));
        }
        let linked = [from, to]
            .into_iter()
            .find_map(|w| self.has(w, Rule::GiveBeside));
        if let (true, Some(s)) = (self.next_to(from, to), linked) {
            return Some(s.by());
        }
        if key {
            return None;
        }
        if self.at_home(to) && self.cell(from).is_some() {
            if let Some(s) = self.own(to, Rule::HomeVault) {
                return Some(s.by());
            }
        }
        if self.cell(from).is_none() || self.cell(to).is_none() {
            return None;
        }
        for (a, b) in [(from, to), (to, from)] {
            let pal = self.has(a, Rule::PenPal);
            if let Some(s) = pal.filter(|s| self.var(a, s.id) == self.code(b)) {
                return Some(s.by());
            }
        }
        None
    }

    /// Every [`Action::Give`] possible now.
    pub fn gifts(&self) -> Vec<Action> {
        if matches!(self.stage, Stage::Over | Stage::Draft) {
            return Vec::new();
        }
        self.gifts_of(self.turn)
            .into_iter()
            .map(|(from, to)| Action::Give {
                from: from.1,
                to: to.1,
            })
            .collect()
    }

    pub(super) fn gifts_of(&self, player: usize) -> Vec<(Who, Who)> {
        let mut gifts = Vec::new();
        for from in self.of(player) {
            for to in self.of(player) {
                if from != to && self.is_loaded(from) && self.can_give(from, to) {
                    gifts.push((from, to));
                }
            }
        }
        gifts
    }

    fn can_give(&self, from: Who, to: Who) -> bool {
        if self.has_key(from) {
            let takes = !self.has_key(to);
            return takes
                && self.own(from, Rule::KeepKey).is_none()
                && self.gift_by(from, to, true).is_some();
        }
        self.can_donate(from, to) && self.gift_by(from, to, false).is_some()
    }

    /// true if a pawn could take the points of another one.
    pub(super) fn can_donate(&self, from: Who, to: Who) -> bool {
        // Points cannot make a second key, nor add to the one there is.
        let sum = self.points(from) + self.points(to);
        let second_key = self.team_key(from.0) && sum >= KEY_POINTS;
        self.points(from) > 0
            && !self.has_key(to)
            && !second_key
            && self.points(to) < KEY_POINTS
            // They would be lost.
            && !(self.waits_for_lap(to) && self.points(to) + 1 >= self.key_cost(to))
            && !(self.at_home(to) && self.points(to) >= self.room(to))
    }

    /// Gives the key, or else the points.
    pub(super) fn give(&mut self, from: Who, to: Who) -> Res {
        let key = self.has_key(from);
        if let Some((w, id)) = self.gift_by(from, to, key) {
            self.fire(w, id);
        }
        if key {
            self.hand_over(from, to)
        } else {
            self.donate(from, to, None)
        }
    }

    /// Offers two pawns to give each other their points.
    pub(super) fn swap_points(&mut self, by: Who, id: u16, a: Who, b: Who) -> Res {
        let mut ways = vec![(a, b), (b, a)];
        ways.retain(|&(from, to)| self.can_donate(from, to));
        if ways.is_empty() {
            return Ok(());
        }
        let mut labels: Vec<String> = ways
            .iter()
            .map(|&(from, to)| {
                format!(
                    "{} → {}: {} points",
                    self.name(from),
                    self.name(to),
                    self.points(from)
                )
            })
            .collect();
        labels.push("No".into());
        let i = self.pick_label(by, id, "give points?", &labels)?;
        if let Some(&(from, to)) = ways.get(i) {
            self.fire(by, id);
            self.donate(from, to, None)?;
        }
        Ok(())
    }

    /// Moves the points of a pawn, or some of them, to another one.
    pub(super) fn donate(&mut self, from: Who, to: Who, some: Option<u32>) -> Res {
        let points = self.points(from);
        let given = some.unwrap_or(points).min(points);
        if given == 0 {
            return Ok(());
        }
        self.pay(from, given);
        self.news.push(format!(
            "gave {given} points from pawn {} to pawn {}",
            self.name(from),
            self.name(to)
        ));
        if self.team_key(to.0) || self.cell(to).is_none() {
            // It can hold them, though it could not bank them.
            let most = if self.at_home(to) {
                self.room(to)
            } else {
                KEY_POINTS - 1
            };
            let pawn = self.pawn_mut(to);
            pawn.points = (pawn.points + given).min(most).max(pawn.points);
        } else {
            self.deposit(to, given)?;
        }
        Ok(())
    }

    /// Gives the key to an ally by hand.
    pub(super) fn hand_over(&mut self, from: Who, to: Who) -> Res {
        self.news.push(format!(
            "gave the key from pawn {} to pawn {}",
            self.name(from),
            self.name(to)
        ));
        self.move_key(from, to)
    }

    // Losing the key.

    /// Destroys the key of a pawn, unless an ability saves it.
    pub(super) fn lose_key(&mut self, who: Who) -> Res {
        let team = who.0;
        for s in self.ours_on(team, Rule::BackupKey) {
            if s.who != who {
                self.fire(s.who, s.id);
                return self.move_key(who, s.who);
            }
        }
        self.pawn_mut(who).has_key = false;
        self.key_gone(team);
        if self.cell(who).is_none() {
            return Ok(());
        }
        for s in self.ours_on(team, Rule::PointsOnLostKey) {
            if s.who != who {
                self.fire(s.who, s.id);
                self.gain(s.who, s.count())?;
            }
        }
        Ok(())
    }

    /// One step from a pawn towards another one, forward or back.
    pub(super) fn toward(&self, from: Who, to: Who) -> i64 {
        match (self.ahead(from, to), self.ahead(to, from)) {
            (Some(0), _) | (None, _) | (_, None) => 0,
            (Some(ahead), Some(back)) => {
                if ahead <= back {
                    1
                } else {
                    -1
                }
            }
        }
    }

    /// What starts again once a team's key is spent or destroyed.
    pub(super) fn key_gone(&mut self, team: usize) {
        self.spent
            .retain(|&(w, _), limit| w.0 != team || *limit != Limit::KeySpent);
    }

    /// Makes a team's next key cheaper.
    pub(super) fn lower_cost(&mut self, team: usize, cost: u32) {
        let now = self.next_cost[team].unwrap_or(KEY_POINTS);
        self.next_cost[team] = Some(now.min(cost));
    }
}
