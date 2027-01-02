//! The abilities a player starts, with a roll, with a bonus or for free.
//!
//! [`Match::uses_of`] says which are possible, [`Match::do_use`] does them.

use super::ask::Res;
use super::catalog::AbilityRef;
use super::changes::{Cost, Deed, Fit, Place, Power, Rest, Rule, Side};
use super::effects::{End, Kind};
use super::model::{Action, Stage, Who, AGAIN_ROLL, SPAWN_ROLL, SQUARE_CAPACITY, TEAM};
use super::moves;
use super::turn_state::{Bind, Only};
use super::Match;

impl Match {
    /// true if an ability is used without the roll.
    pub(super) fn is_free(&self, ability: AbilityRef) -> bool {
        match ability.power().map(|p| p.cost) {
            Some(Cost::Free | Cost::BeforeRoll) => true,
            Some(Cost::Roll | Cost::ChangesRoll | Cost::Bonus) => false,
            None => true,
        }
    }

    /// The abilities a pawn can use now: those that are free, or those that take
    /// the roll or the bonus.
    pub(super) fn uses_of(&self, who: Who, free: bool) -> Vec<Action> {
        let mut uses = Vec::new();
        if !free && self.at_home(who) {
            if let Stage::Spend {
                value,
                bonus: false,
            } = self.stage
            {
                if self.now.bind.is_none() && value == SPAWN_ROLL && self.can_exit(who) {
                    uses.push(Action::ComeOut(who.1));
                }
            }
        }
        for &ability in self.kit(who) {
            let Some(power) = ability.power() else {
                continue;
            };
            if !self.works(who, ability) || self.points(who) < power.price {
                continue;
            }
            let possible = if self.is_free(ability) {
                free && self.can_use(who, ability, &power, 0)
            } else if let (false, Stage::Spend { value, bonus }) = (free, self.stage) {
                let right = bonus == (power.cost == Cost::Bonus);
                let bound = self
                    .now
                    .bind
                    .is_some_and(|b| b.what != Only::Any || b.pawn.is_some_and(|p| p != who.1));
                right && !bound && self.can_use(who, ability, &power, value)
            } else {
                false
            };
            if possible {
                uses.push(Action::Use {
                    pawn: who.1,
                    ability,
                });
            }
        }
        uses
    }

    /// true unless a pawn is out of the reach of the abilities of a foe.
    pub(super) fn can_target(&self, who: Who, target: Who) -> bool {
        who.0 == target.0 || self.own(target, Rule::Immune).is_none()
    }

    /// The foes of a pawn that its abilities can be used on.
    fn preys(&self, who: Who) -> Vec<Who> {
        let mut foes = self.foes(who.0);
        foes.retain(|&f| self.can_target(who, f));
        foes
    }

    /// The pawns a power can be used on, if it has a target.
    fn targets(&self, who: Who, power: &Power, value: u32) -> Vec<Who> {
        let mut pawns = match power.on {
            None => Vec::new(),
            Some(Side::Foes(reach)) => self.foes_near(who, reach),
            Some(Side::Allies(reach)) => self.allies_near(who, reach),
            Some(Side::Both(reach)) => {
                let mut near = self.foes_near(who, reach);
                near.extend(self.allies_near(who, reach));
                near
            }
        };
        pawns.retain(|&p| {
            self.can_target(who, p) && power.fits.iter().all(|&fit| self.fits(who, p, fit, value))
        });
        pawns
    }

    /// true if a pawn is what a power of another one needs.
    fn fits(&self, who: Who, target: Who, fit: Fit, value: u32) -> bool {
        let roll = value as usize;
        match fit {
            Fit::Lone => self.is_lone(target),
            Fit::HasPoints => self.points(target) > 0,
            Fit::Unloaded => !self.is_loaded(target),
            Fit::NotCarrier => !self.has_key(target),
            Fit::Unshielded => !self.under(Kind::Shield, target),
            Fit::AtRoll => self.gap_of(who, target) == roll,
            Fit::Ahead(most) => self.ahead(who, target).is_some_and(|d| d > 0 && d <= most),
            Fit::OffSafe => !self.on_safe(target),
            Fit::OffStart => self.cell(target) != Some(self.start(target.0)),
            Fit::HasAbility => !self.kit(target).is_empty(),
            Fit::HasLendable => self.lent_by(target).is_some(),
        }
    }

    /// The ability another pawn can borrow from one, if it has any. Those for
    /// borrowing are not lent.
    fn lent_by(&self, who: Who) -> Option<AbilityRef> {
        self.kit(who).iter().copied().find(|&ability| {
            let deed = ability.power().map(|p| p.deed);
            deed != Some(Deed::Borrow)
        })
    }

    fn gap_of(&self, a: Who, b: Who) -> usize {
        match (self.cell(a), self.cell(b)) {
            (Some(a), Some(b)) => self.gap(a, b),
            _ => usize::MAX,
        }
    }

    /// true if a pawn can use its power now, with a roll or a bonus, or 0 for
    /// neither.
    fn can_use(&self, who: Who, ability: AbilityRef, power: &Power, value: u32) -> bool {
        let there = match power.place {
            Place::Track => self.cell(who).is_some(),
            Place::Anywhere => true,
        };
        there
            && (power.cost != Cost::BeforeRoll || self.stage == Stage::Roll)
            && power.rolls.fit(value)
            && power.when.iter().all(|&w| self.is_when(w, who))
            && (power.on.is_none() || !self.targets(who, power, value).is_empty())
            && self.can_do(who, ability, power.deed, value)
    }

    /// What a deed needs of its own.
    fn can_do(&self, who: Who, ability: AbilityRef, deed: Deed, value: u32) -> bool {
        let team = who.0;
        let allies = || self.allies(who);
        match deed {
            Deed::UseTwice => self.var(who, ability) == 0,
            Deed::BankInstead(_) => self.can_bank(who),
            Deed::ExtraTurn => !self.now.memory.again && !self.now.memory.gifted,
            Deed::CallPass(n) => self
                .carrier_of(team)
                .is_some_and(|c| self.throw_from(c, who, n).is_some()),
            Deed::PassBonus => allies()
                .iter()
                .any(|&a| self.throw_from(who, a, value).is_some()),
            Deed::PassToSquare => !self.drop_cells(who, value).is_empty(),
            Deed::PassBlind | Deed::Split(Rest::Ally) => !allies().is_empty(),
            Deed::AddRolls(_) => self.now.bonus.is_some_and(|b| b.capture),
            Deed::BuyRoll => matches!(self.stage, Stage::Spend { .. } | Stage::End),
            Deed::BackAndBank => {
                let back = moves::Way::hop(true, false, false);
                self.can_bank(who)
                    && self
                        .route(who, i64::from(value), back)
                        .is_some_and(|p| self.can_end(&p))
            }
            Deed::JumpAcross => self.across(who).is_some(),
            Deed::BuySteps(_) => self.can_hop(who, 1),
            Deed::MoveAllies(n) => allies().iter().any(|&a| self.can_offer(a, self.long(n))),
            Deed::MoveBarrier => {
                self.in_barrier(who)
                    && (self.can_shift_barrier(who, 1) || self.can_shift_barrier(who, -1))
            }
            Deed::PushAll(_) => !self.preys(who).is_empty(),
            Deed::SwapFoes => self.preys(who).len() >= 2,
            Deed::LowerCost(n) => self
                .costs
                .next(team)
                .is_none_or(|cost| cost > self.key_share(n)),
            Deed::RaiseCost(_) => self.others(team).any(|t| self.costs.surcharge(t) == 0),
            Deed::ChoosePenPal => self.var(who, ability) == 0,
            Deed::MarkPlain(_) => !self.spots().is_empty(),
            Deed::MarkSafeForTurn(reach) => !self.safe_near(who, reach).is_empty(),
            Deed::MarkSafeOnce(_) => !self
                .tokens
                .iter()
                .any(|t| t.ability == ability && t.by == who),
            Deed::MarkEmpty(many) => !self.token_cells(who, ability, many).is_empty(),
            Deed::Shift => !self.unpicked().is_empty(),
            // The rest only need what their power says.
            _ => true,
        }
    }

    /// Uses an ability. false if it leaves the roll to be spent.
    pub(super) fn do_use(&mut self, who: Who, ability: AbilityRef) -> Res<bool> {
        let value = match self.stage {
            Stage::Spend { value, .. } => value,
            _ => 0,
        };
        let Some(power) = ability.power() else {
            return Ok(true);
        };
        let targets = self.targets(who, &power, value);
        // Those with something else to choose are noted once it is chosen.
        if power.cost != Cost::BeforeRoll {
            self.fire(who, ability);
        }
        if power.unlimited {
            self.abilities.refresh(who, ability);
        }
        self.pay(who, power.price);
        if power.cost == Cost::Roll {
            self.now.last_used = Some(who.1);
        }
        self.do_deed(who, ability, &power, value, &targets)?;
        Ok(power.cost != Cost::ChangesRoll)
    }

    fn do_deed(
        &mut self,
        who: Who,
        ability: AbilityRef,
        power: &Power,
        value: u32,
        targets: &[Who],
    ) -> Res {
        let team = who.0;
        let own = Bind {
            pawn: Some(who.1),
            what: Only::Any,
        };
        match power.deed {
            // Rolls that become something else.
            Deed::Reroll { own: only } => {
                let new = self.die()?;
                self.change_roll(new, true)?;
                if only {
                    self.now.bind = Some(own);
                }
            }
            Deed::Flip => {
                self.change_roll(7 - value.min(6), false)?;
                self.now.bind = Some(own);
            }
            Deed::AddRoll(most) => {
                let sum = value + self.die()?;
                if sum > most {
                    return Ok(());
                }
                self.stage = Stage::Spend {
                    value: sum,
                    bonus: false,
                };
                self.now.bind = Some(own);
            }
            Deed::Split(rest) => self.split_roll(who, ability, rest, value)?,
            Deed::UseTwice => self.set(who, ability, 1),
            // Rolls kept for later.
            Deed::PassBlind => self.pass_blind(who, ability)?,
            Deed::AddRolls(n) => self.now.extra.extend(vec![false; n]),
            Deed::BuyRoll => {
                self.now.extra.push(false);
                if self.stage == Stage::End {
                    self.next_roll();
                }
            }
            // Pawns that change places.
            Deed::Swap => {
                if let Some(p) =
                    self.pick(who, ability, "swap places with whom?", targets, false)?
                {
                    self.swap_places(who, p);
                }
            }
            Deed::SwapWithCarrier => {
                if let Some(c) = self.carrier_of(team) {
                    self.swap_places(who, c);
                }
            }
            Deed::JumpTo => {
                if let Some(cell) = self
                    .pick(who, ability, "jump to whom?", targets, false)?
                    .and_then(|p| self.cell(p))
                {
                    self.jump(who, cell, false)?;
                }
            }
            Deed::BuySteps(most) => {
                // The first one is paid.
                let paid = (self.points(who) + power.price) / power.price.max(1);
                let numbers: Vec<u32> = (1..=paid.min(most))
                    .filter(|&n| self.can_hop(who, i64::from(n)))
                    .collect();
                let n = self.pick_number(who, ability, "how many squares?", &numbers)?;
                self.pay(who, power.price * n.saturating_sub(1));
                self.hop(who, who, i64::from(n), false)?;
            }
            Deed::BackAndBank => {
                self.hop(who, who, -i64::from(value), false)?;
                self.bank(who, value)?;
            }
            Deed::MoveAllies(n) => self.offer_all((who, ability), self.long(n))?,
            Deed::MoveBarrier => self.move_barrier(who, ability)?,
            // Shields.
            Deed::ShieldSelf => self.shield(who, ability),
            // Foes that move.
            Deed::PushByRoll => self.push_foe(who, ability, targets, -i64::from(value))?,
            Deed::Push(n) => self.push_foe(who, ability, targets, -n)?,
            Deed::SendToStart => {
                if let Some(f) = self.pick(who, ability, "send back whom?", targets, false)? {
                    if self.start_is_free(f) {
                        self.jump_to(f, 0, false)?;
                    }
                }
            }
            Deed::SendHome => {
                if let Some(f) = self.pick(who, ability, "capture whom?", targets, false)? {
                    self.strike(f)?;
                }
            }
            // What foes cannot do.
            Deed::Stun => {
                if let Some(f) = self.pick(who, ability, "stop whom?", targets, false)? {
                    self.stun(who, ability, f);
                }
            }
            Deed::Hex => {
                if let Some(foe) = self.pick_team(who, ability)? {
                    self.set(who, ability, foe as i64 + 1);
                }
            }
            Deed::RaiseCost(n) => {
                // Only once for each key: it could not be built any more.
                let mut teams: Vec<usize> = self.others(team).collect();
                teams.retain(|&t| self.costs.surcharge(t) == 0);
                if let Some(foe) = self.pick_team_of(who, ability, teams)? {
                    self.costs.raise(foe, self.key_share(n));
                }
            }
            Deed::BanBanks => {
                for foe in self.others(team).collect::<Vec<_>>() {
                    self.affect(Kind::NoBank, (foe, TEAM), who, ability, End::Start(team));
                }
            }
            // Points and the key.
            Deed::ChoosePenPal => {
                if let Some(a) = self.pick(who, ability, "mark which ally?", targets, false)? {
                    self.set(who, ability, self.code(a));
                }
            }
            Deed::DestroyKey(points) => {
                self.lose_key(who)?;
                if !self.team_key(team) {
                    self.pawn_mut(who).points = self.key_share(points);
                }
            }
            Deed::CallKey => {
                if let Some(c) = self.carrier_of(team) {
                    self.move_key(c, who);
                }
            }
            Deed::PassToSquare => {
                let cells = self.drop_cells(who, value);
                if let (Some(from), Some(to)) = (
                    self.cell(who),
                    self.pick_cell(who, ability, "leave the key where?", &cells)?,
                ) {
                    if self.gauntlet(who, from, to, value)? {
                        self.pawn_mut(who).has_key = false;
                        self.mark(who, ability, to, None);
                    } else {
                        self.lose_key(who)?;
                    }
                }
            }
            // Markers.
            Deed::DropKey => {
                if let Some(cell) = self.cell(who) {
                    self.pawn_mut(who).has_key = false;
                    self.mark(who, ability, cell, None);
                }
            }
            Deed::MarkPlain(most) => {
                let spots = self.spots();
                if let Some(c) = self.pick_cell(who, ability, "which square is safe?", &spots)? {
                    let old: Vec<usize> = (0..self.tokens.len())
                        .filter(|&i| self.tokens[i].ability == ability && self.tokens[i].by == who)
                        .collect();
                    if old.len() >= most {
                        self.tokens.remove(old[0]);
                    }
                    self.mark(who, ability, c, None);
                }
            }
            Deed::MarkSafeForTurn(reach) => {
                let cells = self.safe_near(who, reach);
                if let Some(c) =
                    self.pick_cell(who, ability, "which square protects no one?", &cells)?
                {
                    self.mark(who, ability, c, Some(team));
                }
            }
            Deed::MarkSafe(reach) | Deed::MarkSafeOnce(reach) => {
                self.tokens.retain(|t| t.ability != ability || t.by != who);
                let cells = self.safe_near(who, reach);
                if let Some(c) = self.pick_cell(who, ability, "mark which safe square?", &cells)? {
                    self.mark(who, ability, c, None);
                }
            }
            // Abilities.
            Deed::Borrow => {
                if let Some(p) = self.pick(who, ability, "whose ability?", targets, false)? {
                    if let Some(lent) = self.lent_by(p) {
                        self.abilities.lend(who, lent);
                    }
                }
            }
            Deed::SwapTeamKits => {
                let mut team: Vec<Who> = self.of(team).collect();
                if let Some(a) = self.pick(who, ability, "swap whose ability?", &team, false)? {
                    team.retain(|&p| p != a);
                    if let Some(b) = self.pick(who, ability, "with whose?", &team, false)? {
                        self.swap_kits(a, b);
                    }
                }
            }
            Deed::Disarm => {
                if let Some(f) = self.pick(who, ability, "disarm whom?", targets, false)? {
                    let end = self.next_turn(f.0);
                    self.affect(Kind::Mute, f, who, ability, end);
                    self.affect(Kind::Mute, f, who, ability, End::Now);
                }
            }
            Deed::PushAll(n) => {
                for f in self.preys(who) {
                    self.hop(who, f, -self.long(n), false)?;
                }
            }
            Deed::SwapFoes => {
                let mut foes = self.preys(who);
                if let Some(a) = self.pick(who, ability, "swap which foe?", &foes, false)? {
                    foes.retain(|&f| f != a);
                    if let Some(b) = self.pick(who, ability, "with which one?", &foes, false)? {
                        self.swap_places(a, b);
                    }
                }
            }
            Deed::GambleShot(least) => {
                if let Some(f) = self.pick(who, ability, "shoot whom?", targets, false)? {
                    let hit = self.die()? >= least;
                    self.strike(if hit { f } else { who })?;
                }
            }
            Deed::Confuse => {
                if let Some(f) = self.pick(who, ability, "confuse whom?", targets, false)? {
                    self.affect(Kind::Confused, f, who, ability, End::Never);
                }
            }
            Deed::Bench => {
                if let Some(foe) = self.pick_team(who, ability)? {
                    let end = self.next_turn(foe);
                    self.affect(Kind::Skip, (foe, TEAM), who, ability, end);
                }
            }
            Deed::TakePoints(most) => {
                if let Some(f) =
                    self.pick(who, ability, "take points from whom?", targets, false)?
                {
                    let n = self.points(f).min(most);
                    self.pay(f, n);
                    self.gain(who, n)?;
                }
            }
            Deed::GivePoints => {
                if let Some(a) = self.pick(who, ability, "who gets the points?", targets, false)? {
                    self.gain(a, self.gift())?;
                }
            }
            Deed::LowerCost(n) => self.lower_cost(team, self.key_share(n)),
            // Turns.
            Deed::ChooseRoll => {
                let sides: Vec<u32> = (1..=6).collect();
                let n = self.pick_number(who, ability, "what do you roll?", &sides)?;
                self.fire(who, ability);
                self.rolled(n)?;
            }
            Deed::BankInstead(n) => {
                self.fire(who, ability);
                self.bank(who, n)?;
                self.after_action()?;
            }
            Deed::ExtraTurn => self.now.memory.again = true,
            Deed::TimeOut => {
                self.fire(who, ability);
                for p in self.team_on(team) {
                    self.shield(p, ability);
                }
                self.after_action()?;
            }
            // Its own place.
            Deed::JumpAcross => {
                if let Some(cell) = self.across(who) {
                    self.jump(who, cell, false)?;
                }
            }
            Deed::Wall => self.affect(Kind::Wall, who, who, ability, End::Start(team)),
            // Passes.
            Deed::CallPass(n) => {
                if let Some(c) = self.carrier_of(team) {
                    if let Some(throw) = self.throw_from(c, who, n) {
                        self.throw_key(throw)?;
                    }
                }
            }
            Deed::PassBonus => {
                let mut allies = self.allies(who);
                allies.retain(|&a| self.throw_from(who, a, value).is_some());
                if let Some(a) = self.pick(who, ability, "pass the key to whom?", &allies, false)? {
                    if let Some(throw) = self.throw_from(who, a, value) {
                        self.throw_key(throw)?;
                    }
                }
            }
            Deed::MarkEmpty(many) => {
                self.tokens.retain(|t| t.ability != ability || t.by != who);
                for _ in 0..many {
                    let cells = self.token_cells(who, ability, many);
                    let text = "where does the marker go?";
                    if let Some(c) = self.pick_cell(who, ability, text, &cells)? {
                        self.mark(who, ability, c, None);
                    }
                }
            }
            // Abilities.
            Deed::Shift => {
                if let Some(new) = self.pick_unpicked(who, ability)? {
                    self.abilities.set_kit(who, vec![new]);
                }
            }
        }
        Ok(())
    }

    /// Uses a part of the roll now, and leaves the rest for later.
    fn split_roll(&mut self, who: Who, ability: AbilityRef, rest: Rest, value: u32) -> Res {
        let numbers: Vec<u32> = (1..value).collect();
        let n = self.pick_number(who, ability, "how much of it goes first?", &numbers)?;
        let mut others: Vec<Who> = self.of(who.0).filter(|&p| p != who).collect();
        others.retain(|&p| match rest {
            Rest::Ally => self.cell(p).is_some(),
            Rest::Itself => false,
        });
        let (other, what) = if rest == Rest::Itself {
            (Some(who), Only::Any)
        } else {
            let other = self.pick(who, ability, "who uses the rest?", &others, false)?;
            (other, Only::Move)
        };
        let bind = |p: Option<Who>| Bind {
            pawn: p.map(|p| p.1),
            what,
        };
        self.now.rests.push((value - n, Some(bind(other))));
        self.now.bind = Some(bind(Some(who)));
        self.stage = Stage::Spend {
            value: n,
            bonus: false,
        };
        Ok(())
    }

    /// Rolls to pass the key to an ally chosen before.
    fn pass_blind(&mut self, who: Who, ability: AbilityRef) -> Res {
        let allies = self.allies(who);
        let text = "pass the key to whom, before rolling?";
        let Some(to) = self.pick(who, ability, text, &allies, true)? else {
            return Ok(());
        };
        self.fire(who, ability);
        let n = self.die()?;
        self.now.memory.rolls += 1;
        self.roll = Some(n);
        self.roller = Some(self.turn);
        if n == AGAIN_ROLL {
            self.sixth();
        }
        self.set(who, ability, self.code(to));
        // Unless it is too short to pass.
        if let Some(throw) = self.throw_from(who, to, n) {
            self.throw_key(throw)?;
        }
        self.set(who, ability, 0);
        self.after_action()
    }

    fn move_barrier(&mut self, who: Who, ability: AbilityRef) -> Res {
        let mut ways = vec![1, -1];
        ways.retain(|&n| self.can_shift_barrier(who, n));
        let labels: Vec<String> = ways
            .iter()
            .map(|&n| if n > 0 { "Forward" } else { "Back" }.to_string())
            .collect();
        let i = self.pick_label(who, ability, "which way?", &labels)?;
        let way = ways.get(i).copied().unwrap_or(1);
        let mates = self.mates(who);
        if let Some(cell) = self.cell(who).map(|c| self.shift(c, way)) {
            for p in mates.into_iter().chain([who]) {
                self.jump(p, cell, false)?;
            }
        }
        Ok(())
    }

    /// Replaces the roll in hand. Whether it was a 6, and is one now, counts.
    fn change_roll(&mut self, value: u32, counts: bool) -> Res {
        let six = self.roll == Some(AGAIN_ROLL) && !self.now.quiet && self.now.sixes > 0;
        if six {
            self.now.sixes -= 1;
            self.now.encore = false;
        }
        self.roll = Some(value);
        self.roller = Some(self.turn);
        self.stage = Stage::Spend {
            value,
            bonus: false,
        };
        if value == AGAIN_ROLL && counts && !self.now.quiet {
            self.sixth();
        } else if value == AGAIN_ROLL {
            self.now.quiet = true;
        }
        Ok(())
    }

    fn push_foe(&mut self, who: Who, ability: AbilityRef, targets: &[Who], steps: i64) -> Res {
        let text = format!("move which foe {}?", steps.abs());
        if let Some(f) = self.pick(who, ability, &text, targets, false)? {
            self.hop(who, f, steps, false)?;
        }
        Ok(())
    }

    fn start_is_free(&self, who: Who) -> bool {
        self.on_cell(self.start(who.0)).len() < SQUARE_CAPACITY
    }

    fn pick_team(&mut self, who: Who, ability: AbilityRef) -> Res<Option<usize>> {
        let teams = self.others(who.0).collect();
        self.pick_team_of(who, ability, teams)
    }

    fn pick_team_of(
        &mut self,
        who: Who,
        ability: AbilityRef,
        teams: Vec<usize>,
    ) -> Res<Option<usize>> {
        let labels: Vec<String> = teams.iter().map(|t| format!("Player {}", t + 1)).collect();
        let i = self.pick_label(who, ability, "which player?", &labels)?;
        Ok(teams.get(i).copied())
    }

    /// A pass that does not end on a pawn duels every foe it crosses, plainly.
    /// true if it gets there.
    fn gauntlet(&mut self, who: Who, from: usize, to: usize, value: u32) -> Res<bool> {
        let (ahead, back) = (self.dist(from, to), self.dist(to, from));
        let foes = |way: i64, reach: usize| -> Vec<Who> {
            (1..reach as i64)
                .flat_map(|n| self.on_cell(self.shift(from, n * way)))
                .filter(|p| p.0 != who.0)
                .collect()
        };
        let mut ways = Vec::new();
        for (way, reach) in [(1, ahead), (-1, back)] {
            if reach <= value as usize {
                ways.push(foes(way, reach));
            }
        }
        let foes = ways.into_iter().min_by_key(Vec::len).unwrap_or_default();
        for _ in foes {
            self.dueled = true;
            let (ours, theirs) = (self.die()?, self.die()?);
            if theirs >= ours {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The square straight across the board, if there is room for a pawn.
    fn across(&self, who: Who) -> Option<usize> {
        let cell = self.shift(self.cell(who)?, self.ring() as i64 / 2);
        self.has_room(who, cell).then_some(cell)
    }

    /// Empty safe squares a pass reaches.
    fn drop_cells(&self, who: Who, value: u32) -> Vec<usize> {
        let mut cells = self.safe_near(who, value as usize);
        cells.retain(|&c| self.on_cell(c).is_empty());
        cells
    }

    fn safe_near(&self, who: Who, reach: usize) -> Vec<usize> {
        (0..self.ring())
            .filter(|&c| self.is_safe(c) && self.near_cell(who, c, reach))
            .collect()
    }

    /// Empty squares that are not safe, nor next to a safe one.
    fn spots(&self) -> Vec<usize> {
        (0..self.ring())
            .filter(|&c| {
                self.on_cell(c).is_empty() && !(-1..=1).any(|n| self.is_safe(self.shift(c, n)))
            })
            .collect()
    }

    /// Where a marker can go. One that is alone replaces the last one, so it
    /// can also go there.
    fn token_cells(&self, who: Who, ability: AbilityRef, many: usize) -> Vec<usize> {
        let taken = |c: usize| {
            self.tokens
                .iter()
                .any(|t| t.cell == c && !(many == 1 && (t.ability, t.by) == (ability, who)))
        };
        (0..self.ring())
            .filter(|&c| !taken(c) && self.on_cell(c).is_empty())
            .collect()
    }

    fn can_shift_barrier(&self, who: Who, way: i64) -> bool {
        self.cell(who).is_some_and(|c| {
            let next = self.shift(c, way);
            self.on_cell(next).is_empty() && self.can_stop(who, next)
        })
    }

    fn swap_kits(&mut self, a: Who, b: Who) {
        let (kit_a, kit_b) = (self.kit(a).to_vec(), self.kit(b).to_vec());
        self.abilities.set_kit(a, kit_b);
        self.abilities.set_kit(b, kit_a);
    }
}
