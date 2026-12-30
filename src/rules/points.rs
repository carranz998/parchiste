//! Banking points, giving them, and building, giving and losing the key.

use serde::{Deserialize, Serialize};

use super::ask::Res;
use super::catalog::{AbilityRef, Limit};
use super::changes::{Marker, Rule};
use super::effects::{End, Kind, Token};
use super::model::{Action, Stage, Who, AGAIN_ROLL, TEAM};
use super::query::Source;
use super::turn_state::Only;
use super::Match;

/// What changes the price of a team's keys, by team.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct KeyCosts {
    /// What the next key costs, if it is cheaper.
    next_cost: Vec<Option<u32>>,
    /// What foes add to it.
    surcharge: Vec<u32>,
}

impl KeyCosts {
    pub(super) fn new(players: usize) -> Self {
        Self {
            next_cost: vec![None; players],
            surcharge: vec![0; players],
        }
    }

    /// The price of the next key of a team, if it is not the usual one.
    pub(super) fn next(&self, team: usize) -> Option<u32> {
        self.next_cost[team]
    }

    /// What foes add to the next key of a team, or 0.
    pub(super) fn surcharge(&self, team: usize) -> u32 {
        self.surcharge[team]
    }

    /// Foes add to the next key of a team.
    pub(super) fn raise(&mut self, team: usize, points: u32) {
        self.surcharge[team] = points;
    }

    /// The team has built its next key: the one after it costs the usual.
    fn reset(&mut self, team: usize) {
        self.next_cost[team] = None;
        self.surcharge[team] = 0;
    }
}

impl Match {
    /// The points that make a pawn the carrier.
    pub fn key_cost(&self, who: Who) -> u32 {
        let team = who.0;
        if let Some(s) = self.second_key(who) {
            return self.key_share(s.count()) + self.costs.surcharge(team);
        }
        let cheapest = self
            .has(who, Rule::KeyCost)
            .into_iter()
            .chain(self.ours(team, Rule::TeamKeyCost))
            .map(|s| self.key_share(s.count()))
            .chain(self.altar(who).map(|(_, cost)| cost))
            .chain(self.costs.next(team))
            .min()
            .unwrap_or(self.key_points());
        cheapest + self.costs.surcharge(team)
    }

    /// The marker of its team a pawn is on that makes the key cheaper, and how
    /// much it costs there.
    fn altar(&self, who: Who) -> Option<(Token, u32)> {
        let cell = self.cell(who)?;
        self.tokens.iter().find_map(|t| match t.marker() {
            Some(Marker::KeyCost(cost)) if t.cell == cell && t.by.0 == who.0 => {
                Some((*t, self.key_share(cost)))
            }
            _ => None,
        })
    }

    /// What lets a pawn build a key while its team has one, but not two.
    fn second_key(&self, who: Who) -> Option<Source> {
        let keys = self.of(who.0).filter(|&p| self.has_key(p)).count();
        self.has(who, Rule::TwinKey)
            .filter(|_| keys == 1 && !self.has_key(who))
    }

    /// The most points a pawn can hold while its team has a key, and what lets it.
    fn side_savings(&self, who: Who) -> Option<Source> {
        self.second_key(who).or_else(|| {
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
        if self.cell(who).is_none() {
            return 0;
        }
        let most = if self.team_key(who.0) {
            match (self.second_key(who), self.side_savings(who)) {
                (Some(_), _) => self.key_cost(who),
                (None, savings) => savings.map_or(0, Source::count),
            }
        } else {
            self.key_cost(who).max(self.key_points()) + 6
        };
        most.min(self.cap(who))
    }

    /// The most points an ability lets a pawn hold.
    fn cap(&self, who: Who) -> u32 {
        self.has(who, Rule::PointsCap)
            .map_or(u32::MAX, |s| self.key_share(s.count()))
    }

    /// true if a foe's ability keeps a pawn from banking.
    fn bank_blocked(&self, who: Who) -> bool {
        if self.under(Kind::NoBank, who) {
            return true;
        }
        self.theirs_on(who.0, Rule::BanBankNear)
            .any(|s| self.near(s.who, who, s.reach))
    }

    /// true if a roll can be banked on a pawn.
    pub(super) fn can_bank(&self, who: Who) -> bool {
        if self.is_bound(who, Only::Any) || self.has_key(who) {
            return false;
        }
        self.cell(who).is_some() && self.points(who) < self.room(who) && !self.bank_blocked(who)
    }

    /// Spends a roll on points for a pawn.
    pub(super) fn bank(&mut self, who: Who, value: u32) -> Res {
        let worth = self.roll_worth(who.0, value);
        let mut n = i64::from(worth);
        if let Some(s) = self.side_savings(who).filter(|_| self.team_key(who.0)) {
            // A twin key is noted once it is built.
            if s.who != who {
                self.fire(s.who, s.ability);
            }
        }
        if let Some(s) = self.has(who, Rule::BankSix).filter(|_| value == AGAIN_ROLL) {
            self.fire(who, s.ability);
            n = s.n;
        }
        for s in self.all_own(who, Rule::BankTimes) {
            self.fire(who, s.ability);
            n *= s.n;
        }
        if let Some(s) = self.has(who, Rule::LoseOnOne) {
            self.set(who, s.ability, 1);
        }
        for s in self.theirs_on(who.0, Rule::TitheBank) {
            if self.near(s.who, who, s.reach) && n >= s.n {
                self.fire(s.who, s.ability);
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
                let Some(ally) =
                    self.pick(who, s.ability, "who else gets points?", &others, true)?
                else {
                    break;
                };
                let numbers: Vec<u32> = (1..n).collect();
                let part = self.pick_number(who, s.ability, "how many?", &numbers)?;
                self.fire(who, s.ability);
                n -= part;
                self.deposit(ally, part)?;
            }
        }
        if let Some(s) = self.own(who, Rule::BankAgain) {
            let bad: Vec<String> = (1..=s.n).map(|n| n.to_string()).collect();
            let text = format!("roll again to bank more? A {} loses both", bad.join(" or "));
            if self.may(who, s.ability, &text)? {
                self.fire(who, s.ability);
                let more = self.die()?;
                n = if more <= s.count() { 0 } else { n + more };
            }
        }
        self.deposit(who, n)?;
        self.after_bank(who)
    }

    /// What follows a bank.
    fn after_bank(&mut self, who: Who) -> Res {
        if let Some(s) = self.has(who, Rule::ShieldAfterBank) {
            self.fire(who, s.ability);
            self.shield(who, s.ability);
        }
        for s in self.ours_on(who.0, Rule::BankElsewhere) {
            if s.who != who && !self.team_key(who.0) {
                self.fire(s.who, s.ability);
                self.gain(s.who, s.count())?;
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
        let second = self.team_key(who.0) && self.second_key(who).is_none();
        let builds = self.cell(who).is_some() && !second && room >= cost;
        if total >= cost && builds {
            let more = self.own(who, Rule::MoveOverflow);
            if let Some((token, _)) = self.altar(who) {
                self.tell(token.by, token.ability);
            }
            self.forge(who)?;
            if let Some(s) = more.filter(|_| total > cost) {
                self.offer(s.by(), who, i64::from(total - cost))?;
            }
            return Ok(());
        }
        let most = room.min(cost - 1);
        let points = total.min(most).max(before);
        self.pawn_mut(who).points = points;
        if let Some(s) = self.has(who, Rule::RollAtPoints) {
            if points == s.count() && before != points && who.0 == self.turn {
                self.fire(who, s.ability);
                self.now.extra.push(false);
            }
        }
        Ok(())
    }

    /// Makes a pawn the carrier.
    fn forge(&mut self, who: Who) -> Res {
        let team = who.0;
        if let Some(s) = self.second_key(who) {
            self.fire(who, s.ability);
        }
        let pawn = self.pawn_mut(who);
        pawn.points = 0;
        pawn.has_key = true;
        self.costs.reset(team);
        self.abilities.renew(team, Limit::Key);
        let turn = team == self.turn;
        if let Some(s) = self.has(who, Rule::RollOnKey).filter(|_| turn) {
            self.fire(who, s.ability);
            self.now.extra.push(false);
        }
        for s in self.theirs_on(team, Rule::ShutGateOnKey) {
            self.fire(s.who, s.ability);
            let end = self.next_turn(team);
            self.affect(Kind::Shut, (team, TEAM), s.who, s.ability, end);
            self.affect(Kind::Shut, (team, TEAM), s.who, s.ability, End::Now);
        }
        let pass = self.has(who, Rule::PassOnKey);
        if let Some(s) = pass.filter(|_| turn && self.has_key(who)) {
            let value =
                self.logged_choice(who, s.ability, "pass the key at once with a new roll?")?;
            if let Some(value) = value {
                self.offer_throw(who, value, s.ability, None)?;
            }
        }
        if let Some(s) = self.has(who, Rule::GiveOnKey) {
            let near = self.allies_near(who, s.reach);
            if let Some(a) = self.pick(who, s.ability, "who takes the key?", &near, true)? {
                self.fire(who, s.ability);
                self.hand_over(who, a);
            }
        }
        if let Some(s) = self.has(who, Rule::SafeOnKey) {
            let at = self.cell(who);
            let safe = at.and_then(|at| {
                let safe = self.next_safe(at, 1)?;
                (self.dist(at, safe) <= s.reach && self.has_room(who, safe)).then_some(safe)
            });
            if let Some(safe) = safe {
                if self.may(who, s.ability, "move to the next safe square?")? {
                    self.fire(who, s.ability);
                    self.jump(who, safe, false)?;
                }
            }
        }
        Ok(())
    }

    /// Offers a new roll, and rolls it.
    fn logged_choice(&mut self, who: Who, ability: AbilityRef, text: &str) -> Res<Option<u32>> {
        if !self.may(who, ability, text)? {
            return Ok(None);
        }
        self.fire(who, ability);
        self.die().map(Some)
    }

    /// Changes the carrier, without anything else.
    pub(super) fn move_key(&mut self, from: Who, to: Who) {
        self.pawn_mut(from).has_key = false;
        self.take_key(to);
    }

    /// Gives a pawn a key that nobody has.
    pub(super) fn take_key(&mut self, who: Who) {
        self.pawn_mut(who).has_key = true;
    }

    // Giving.

    /// Why a pawn can give points, or the key, to another one: the ability that
    /// makes it possible, or none on the same square. `None` if it cannot.
    fn gift_by(&self, from: Who, to: Who, key: bool) -> Option<(Who, Option<AbilityRef>)> {
        if self.with(from, to) {
            return Some((from, None));
        }
        let linked = [from, to]
            .into_iter()
            .find_map(|w| self.has(w, Rule::GiveBeside));
        if let (true, Some(s)) = (self.next_to(from, to), linked) {
            return Some((s.who, Some(s.ability)));
        }
        if key {
            return None;
        }
        if self.cell(from).is_none() || self.cell(to).is_none() {
            return None;
        }
        for (a, b) in [(from, to), (to, from)] {
            let pal = self.has(a, Rule::PenPal);
            if let Some(s) = pal.filter(|s| self.var(a, s.ability) == self.code(b)) {
                return Some((s.who, Some(s.ability)));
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
        let second_key = self.team_key(from.0) && sum >= self.key_points();
        self.points(from) > 0
            && !self.has_key(to)
            && !second_key
            && self.points(to) < self.key_points()
            // They would be lost.
            && !(self.waits_for_lap(to) && self.points(to) + 1 >= self.key_cost(to))
            && self.points(to) < self.cap(to)
    }

    /// Gives the key, or else the points.
    pub(super) fn give(&mut self, from: Who, to: Who) -> Res {
        let key = self.has_key(from);
        if let Some((w, Some(ability))) = self.gift_by(from, to, key) {
            self.fire(w, ability);
        }
        if key {
            self.hand_over(from, to);
            Ok(())
        } else {
            self.donate(from, to, None)
        }
    }

    /// Moves the points of a pawn, or some of them, to another one.
    pub(super) fn donate(&mut self, from: Who, to: Who, some: Option<u32>) -> Res {
        let points = self.points(from);
        let given = some.unwrap_or(points).min(points);
        if given == 0 {
            return Ok(());
        }
        self.pay(from, given);
        let double = self.has(from, Rule::DoubleGift);
        self.receive(to, given)?;
        // The rest only as much as does not build the key.
        let spare = (self.key_points() - 1).saturating_sub(self.points(to));
        if let Some(s) = double.filter(|_| spare > 0 && !self.has_key(to)) {
            self.fire(from, s.ability);
            self.receive(to, given.min(spare))?;
        }
        Ok(())
    }

    /// Adds points another pawn gave. It can hold them with a key in its team,
    /// though it could not bank them.
    fn receive(&mut self, who: Who, n: u32) -> Res {
        if !self.team_key(who.0) {
            return self.deposit(who, n);
        }
        let most = (self.key_points() - 1).min(self.cap(who));
        let pawn = self.pawn_mut(who);
        pawn.points = (pawn.points + n).min(most).max(pawn.points);
        Ok(())
    }

    /// Gives the key to an ally by hand.
    pub(super) fn hand_over(&mut self, from: Who, to: Who) {
        self.move_key(from, to);
        if let Some(s) = self.has(from, Rule::ShieldOnHandOver) {
            self.fire(from, s.ability);
            self.shield(to, s.ability);
        }
        let turn = from.0 == self.turn;
        if let Some(s) = self.has(from, Rule::RollOnHandOver).filter(|_| turn) {
            self.fire(from, s.ability);
            self.now.extra.push(false);
        }
    }

    // Losing the key.

    /// Destroys the key of a pawn, unless an ability saves it.
    pub(super) fn lose_key(&mut self, who: Who) -> Res {
        let team = who.0;
        for s in self.ours_on(team, Rule::BackupKey) {
            if s.who != who {
                self.fire(s.who, s.ability);
                self.move_key(who, s.who);
                return Ok(());
            }
        }
        self.pawn_mut(who).has_key = false;
        self.key_destroyed(team);
        if self.cell(who).is_none() {
            return Ok(());
        }
        for s in self.ours_on(team, Rule::PointsOnLostKey) {
            if s.who != who {
                self.fire(s.who, s.ability);
                self.gain(s.who, s.count())?;
            }
        }
        Ok(())
    }

    /// What comes of a team's key being destroyed.
    pub(super) fn key_destroyed(&mut self, team: usize) {
        self.key_gone(team);
        for s in self.ours(team, Rule::KeyCostAfterLoss) {
            self.fire(s.who, s.ability);
            self.lower_cost(team, self.key_share(s.count()));
        }
    }

    /// What starts again once a team's key is spent or destroyed.
    pub(super) fn key_gone(&mut self, team: usize) {
        self.abilities.renew(team, Limit::KeySpent);
    }

    /// Makes a team's next key cheaper.
    pub(super) fn lower_cost(&mut self, team: usize, cost: u32) {
        let now = self.costs.next(team).unwrap_or(self.key_points());
        self.costs.next_cost[team] = Some(now.min(cost));
    }
}
