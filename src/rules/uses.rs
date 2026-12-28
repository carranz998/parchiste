//! The abilities a player starts, with a roll, with a bonus or for free.
//!
//! [`Match::uses_of`] says which are possible, [`Match::do_use`] does them.

use super::changes::{Deed, Fit, Place, Power, Rest, Side};
use super::*;

impl Match {
    /// true if an ability is used without the roll.
    pub(super) fn is_free(&self, id: u16) -> bool {
        match catalog::power(id).map(|p| p.cost) {
            Some(Cost::Free | Cost::BeforeRoll) => true,
            // Once it has kept one.
            Some(Cost::KeepsRoll) => self.of(self.turn).any(|w| self.var(w, id) > 0),
            Some(Cost::Roll | Cost::ChangesRoll | Cost::Bonus) => false,
            None => id != 0,
        }
    }

    /// The abilities a pawn can use now: those that are free, or those that take
    /// the roll or the bonus.
    pub(super) fn uses_of(&self, who: Who, free: bool) -> Vec<Action> {
        let mut uses = Vec::new();
        let mut add = |ability: u16| {
            uses.push(Action::Use {
                pawn: who.1,
                ability,
            });
        };
        if !free && self.at_home(who) {
            if let Stage::Spend {
                value,
                bonus: false,
            } = self.stage
            {
                let five = value == SPAWN_ROLL && self.can_exit(who);
                if self.bind.is_none() && (five || self.exit_by(who, value).is_some()) {
                    add(0);
                }
            }
        }
        for &id in self.kit(who) {
            let Some(power) = catalog::power(id) else {
                continue;
            };
            if !self.works(who, id) || self.points(who) < power.price {
                continue;
            }
            let possible = if self.is_free(id) {
                free && self.can_use(who, id, &power, 0)
            } else if let (false, Stage::Spend { value, bonus }) = (free, self.stage) {
                let right = bonus == (power.cost == Cost::Bonus);
                let bound = self
                    .bind
                    .is_some_and(|b| b.what != Only::Any || b.pawn.is_some_and(|p| p != who.1));
                right && !bound && self.can_use(who, id, &power, value)
            } else {
                false
            };
            if possible {
                add(id);
            }
        }
        uses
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
            Some(Side::Team) => self.of(who.0).filter(|&p| p != who).collect(),
            Some(Side::AtHome) => self.homebodies(who.0),
        };
        pawns.retain(|&p| power.fits.iter().all(|&fit| self.fits(who, p, fit, value)));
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
            Fit::Unmarked => !self.under(Kind::Marked, target),
            Fit::InRoll => self.gap_of(who, target) <= roll,
            Fit::AtRoll => self.gap_of(who, target) == roll,
            Fit::Apart => !self.with(target, who),
            Fit::NotBeside => self.gap_of(who, target) > 1,
            Fit::Ahead(most) => self.ahead(who, target).is_some_and(|d| d > 0 && d <= most),
            Fit::JustBehind => self.ahead(target, who) == Some(1),
            Fit::OnSafe => self.on_safe(target),
            Fit::OffSafe => !self.on_safe(target),
            Fit::FromOffSafe => !self.on_safe(who),
            Fit::OffStart => self.cell(target) != Some(self.start(target.0)),
            Fit::CanMove(steps) => self.can_hop(target, steps),
            Fit::CanComeOut => self.can_exit(target),
            Fit::CanTakePoints => self.can_donate(who, target),
            Fit::HasAbility => !self.kit(target).is_empty(),
            Fit::HasLendable => self.lent_by(target, false).is_some(),
        }
    }

    /// The ability another pawn can borrow from one, if it has any. Those for
    /// borrowing are not lent.
    fn lent_by(&self, who: Who, once_per_game: bool) -> Option<u16> {
        self.kit(who).iter().copied().find(|&id| {
            let deed = catalog::power(id).map(|p| p.deed);
            !matches!(deed, Some(Deed::Borrow { .. }))
                && (once_per_game || catalog::get(id).limit != Some(Limit::Game))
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
    fn can_use(&self, who: Who, id: u16, power: &Power, value: u32) -> bool {
        let there = match power.place {
            Place::Track => self.cell(who).is_some(),
            Place::Hallway => self.inside(who),
            Place::Anywhere => true,
        };
        there
            && (power.cost != Cost::BeforeRoll || self.stage == Stage::Roll)
            && power.rolls.fit(value)
            && power.when.iter().all(|&w| self.is_when(w, who))
            && (power.on.is_none() || !self.targets(who, power, value).is_empty())
            && self.can_do(who, id, power.deed, value)
    }

    /// What a deed needs of its own.
    fn can_do(&self, who: Who, id: u16, deed: Deed, value: u32) -> bool {
        let team = who.0;
        let allies = || self.allies(who);
        match deed {
            Deed::Store | Deed::UseTwice => self.var(who, id) == 0,
            Deed::StoreBank if value > 0 => self.team_key(team) && self.var(who, id) == 0,
            Deed::StoreBank => {
                !self.team_key(team) && self.team_on(team).iter().any(|&p| self.can_bank(p))
            }
            Deed::StorePass if value > 0 => self.var(who, id) == 0,
            Deed::StorePass => {
                let kept = self.var(who, id) as u32;
                self.has_key(who)
                    && allies()
                        .iter()
                        .any(|&a| self.throw_from(who, a, kept).is_some())
            }
            Deed::PassWith(n) => allies()
                .iter()
                .any(|&a| self.throw_from(who, a, n).is_some()),
            Deed::PassToSquare => !self.drop_cells(who, value).is_empty(),
            Deed::PassBlind | Deed::Split(Rest::Ally) => !allies().is_empty(),
            Deed::Split(Rest::InHallway) => self.of(team).any(|p| p != who && self.inside(p)),
            Deed::RerollEachTurn => self.var(who, id) != i64::from(self.turns[team]),
            Deed::AddToNext => self.roll == Some(AGAIN_ROLL) && self.encore && self.held.is_none(),
            Deed::AddRolls(_) => self.bonus.is_some_and(|b| b.capture),
            Deed::BuyRoll => matches!(self.stage, Stage::Spend { .. } | Stage::End),
            Deed::BackAndBank => {
                let back = moves::Way::hop(true, false);
                self.can_bank(who)
                    && self
                        .route(who, i64::from(value), back)
                        .is_some_and(|p| self.can_end(&p))
            }
            Deed::Retreat => self
                .cell(who)
                .and_then(|c| self.next_safe(c, -1))
                .is_some_and(|c| self.has_room(who, c)),
            Deed::BuySteps(_) => self.can_hop(who, 1),
            Deed::MoveCarrier(n) => self.carrier_of(team).is_some_and(|c| self.can_hop(c, n)),
            Deed::MoveAllies(n) => allies().iter().any(|&a| self.can_hop(a, n)),
            Deed::MoveBarrier => {
                self.in_barrier(who)
                    && (self.can_shift_barrier(who, 1) || self.can_shift_barrier(who, -1))
            }
            Deed::PushAll(_) => !self.foes(team).is_empty(),
            Deed::SwapFoes => self.foes(team).len() >= 2,
            Deed::ChoosePenPal => self.var(who, id) == 0,
            Deed::DropPoints | Deed::MarkBeside => !self.empty_beside(who).is_empty(),
            Deed::MarkPlain(_) => !self.spots().is_empty(),
            Deed::MarkSafeForTurn(reach) => !self.safe_near(who, reach).is_empty(),
            Deed::MarkSafeOnce(_) => !self.tokens.iter().any(|t| t.ability == id && t.by == who),
            Deed::MarkEmpty(_) | Deed::MarkUnsafe => !self.token_cells(who, id, deed).is_empty(),
            Deed::RemoveMarker => !self.tokens.is_empty(),
            // The rest only need what their power says.
            _ => true,
        }
    }

    /// Uses an ability. false if it leaves the roll to be spent.
    pub(super) fn do_use(&mut self, who: Who, id: u16) -> Res<bool> {
        let value = match self.stage {
            Stage::Spend { value, .. } => value,
            _ => 0,
        };
        let Some(power) = catalog::power(id) else {
            self.exit_with(who, value)?;
            return Ok(true);
        };
        let targets = self.targets(who, &power, value);
        // Those with something else to choose are noted once it is chosen.
        if !matches!(power.cost, Cost::KeepsRoll | Cost::BeforeRoll) {
            self.fire(who, id);
        }
        if power.unlimited {
            self.spent.remove(&(who, id));
        }
        self.pay(who, power.price);
        if matches!(power.cost, Cost::Roll | Cost::KeepsRoll) {
            self.last_used = Some(who.1);
        }
        self.do_deed(who, id, &power, value, &targets)?;
        Ok(power.cost != Cost::ChangesRoll)
    }

    fn do_deed(&mut self, who: Who, id: u16, power: &Power, value: u32, targets: &[Who]) -> Res {
        let team = who.0;
        let own = Bind {
            pawn: Some(who.1),
            what: Only::Any,
        };
        match power.deed {
            // Rolls that become something else.
            Deed::MakeSix => {
                self.change_roll(AGAIN_ROLL, true)?;
                self.bind = Some(own);
            }
            Deed::Reroll { own: only } => {
                let new = self.die()?;
                self.change_roll(new, true)?;
                if only {
                    self.bind = Some(own);
                }
            }
            Deed::RerollEachTurn => {
                let new = self.die()?;
                self.change_roll(new, true)?;
                self.set(who, id, i64::from(self.turns[team]));
            }
            Deed::Flip => {
                self.change_roll(7 - value.min(6), false)?;
                self.bind = Some(own);
            }
            Deed::AddRoll(most) => {
                let sum = value + self.die()?;
                if sum > most {
                    self.news
                        .push(format!("got {sum}, which wastes both rolls"));
                    return Ok(());
                }
                self.stage = Stage::Spend {
                    value: sum,
                    bonus: false,
                };
                self.bind = Some(own);
            }
            Deed::Split(rest) => self.split_roll(who, id, rest, value)?,
            Deed::UseTwice => self.set(who, id, 1),
            // Rolls kept for later.
            Deed::AddToNext => {
                let step = Bind {
                    what: Only::Move,
                    ..own
                };
                self.held = Some((value, step));
            }
            Deed::Store => self.set(who, id, i64::from(value)),
            Deed::StoreBank | Deed::StorePass if !self.is_free(id) => {
                self.set(who, id, i64::from(value));
            }
            Deed::StoreBank => {
                let kept = self.var(who, id) as u32;
                let mut pawns = self.team_on(team);
                pawns.retain(|&p| self.can_bank(p));
                if let Some(p) = self.pick(who, id, "bank it on whom?", &pawns, true)? {
                    self.fire(who, id);
                    self.set(who, id, 0);
                    self.bank(p, kept)?;
                }
            }
            Deed::StorePass => {
                let kept = self.var(who, id) as u32;
                if self.offer_throw(who, kept, id, None)? {
                    self.fire(who, id);
                    self.set(who, id, 0);
                }
            }
            Deed::PassBlind => self.pass_blind(who, id)?,
            Deed::AddRolls(n) => self.extra.extend(vec![false; n]),
            Deed::BuyRoll => {
                self.extra.push(false);
                if self.stage == Stage::End {
                    self.next_roll();
                }
            }
            // Pawns that change places.
            Deed::BringOut => {
                if let Some(p) = self.pick(who, id, "who comes out?", targets, false)? {
                    self.come_out(p, false)?;
                }
            }
            Deed::TakePlace => {
                let cell = self.cell(who);
                self.send_home(who);
                let mut others = self.homebodies(team);
                others.retain(|&p| p != who);
                if let (Some(p), Some(cell)) = (
                    self.pick(who, id, "who takes its place?", &others, false)?,
                    cell,
                ) {
                    self.news.push("brought a pawn out".into());
                    let to = self.progress_after_exit(p, cell);
                    self.put(p, Some(to), &[]);
                    self.after_exit(p, false)?;
                }
            }
            Deed::Swap => {
                if let Some(p) = self.pick(who, id, "swap places with whom?", targets, false)? {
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
                    .pick(who, id, "jump to whom?", targets, false)?
                    .and_then(|p| self.cell(p))
                {
                    self.jump(who, cell, false)?;
                }
            }
            Deed::Summon => {
                if let (Some(p), Some(cell)) = (
                    self.pick(who, id, "who comes?", targets, false)?,
                    self.cell(who),
                ) {
                    self.jump(p, cell, false)?;
                }
            }
            Deed::Retreat => {
                if let Some(safe) = self.cell(who).and_then(|c| self.next_safe(c, -1)) {
                    self.jump(who, safe, false)?;
                }
            }
            Deed::BuySteps(most) => {
                // The first one is paid.
                let paid = (self.points(who) + power.price) / power.price.max(1);
                let numbers: Vec<u32> = (1..=paid.min(most))
                    .filter(|&n| self.can_hop(who, i64::from(n)))
                    .collect();
                let n = self.pick_number(who, id, "how many squares?", &numbers)?;
                self.pay(who, power.price * n.saturating_sub(1));
                self.hop((who, id), who, i64::from(n), false)?;
            }
            Deed::BackAndBank => {
                self.hop((who, id), who, -i64::from(value), false)?;
                self.bank(who, value)?;
            }
            Deed::MoveTarget(n) => {
                let text = format!("who moves {n}?");
                if let Some(p) = self.pick(who, id, &text, targets, false)? {
                    self.hop((who, id), p, n, false)?;
                }
            }
            Deed::MoveCarrier(n) => {
                if let Some(c) = self.carrier_of(team) {
                    self.hop((who, id), c, n, false)?;
                }
            }
            Deed::MoveAllies(n) => self.offer_all((who, id), n)?,
            Deed::MoveBarrier => self.move_barrier(who, id)?,
            // Shields.
            Deed::ShieldSelf => self.shield(who, id),
            Deed::ShieldTarget => {
                if let Some(p) = self.pick(who, id, "protect whom?", targets, false)? {
                    self.shield(p, id);
                }
            }
            // Foes that move.
            Deed::PushByRoll => self.push_foe(who, id, targets, -i64::from(value))?,
            Deed::Push(n) => self.push_foe(who, id, targets, -n)?,
            Deed::PushAll(n) => {
                for f in self.foes(team) {
                    self.hop((who, id), f, -n, false)?;
                }
            }
            Deed::Lure => {
                if let Some(f) = self.pick(who, id, "lure whom?", targets, false)? {
                    let step = self.toward(f, who);
                    let steps = self.gap_of(f, who) as i64 - 1;
                    self.hop((who, id), f, step * steps, false)?;
                }
            }
            Deed::SwapFoes => {
                let mut foes = self.foes(team);
                if let Some(a) = self.pick(who, id, "swap which foe?", &foes, false)? {
                    foes.retain(|&f| f != a);
                    if let Some(b) = self.pick(who, id, "with which one?", &foes, false)? {
                        self.swap_places(a, b);
                    }
                }
            }
            Deed::SendToStart => {
                if let Some(f) = self.pick(who, id, "send back whom?", targets, false)? {
                    if self.start_is_free(f) {
                        self.jump_to(f, 0, false)?;
                    }
                }
            }
            Deed::SendHome => {
                if let Some(f) = self.pick(who, id, "capture whom?", targets, false)? {
                    self.strike(f)?;
                }
            }
            // What foes cannot do.
            Deed::Stun => {
                if let Some(f) = self.pick(who, id, "stop whom?", targets, false)? {
                    self.stun(who, id, f);
                }
            }
            Deed::Mark => {
                if let Some(f) = self.pick(who, id, "mark whom?", targets, false)? {
                    self.affect(Kind::Marked, f, who, id, End::Never);
                }
            }
            Deed::Hex => {
                if let Some(foe) = self.pick_team(who, id)? {
                    self.set(who, id, foe as i64 + 1);
                }
            }
            Deed::RaiseCost(n) => {
                if let Some(foe) = self.pick_team(who, id)? {
                    self.surcharge[foe] += n;
                }
            }
            Deed::ShutGate => {
                if let Some(foe) = self.pick_team(who, id)? {
                    let end = self.next_turn(foe);
                    self.affect(Kind::Shut, (foe, TEAM), who, id, end);
                }
            }
            Deed::BanBanks => {
                for foe in self.others(team).collect::<Vec<_>>() {
                    self.affect(Kind::NoBank, (foe, TEAM), who, id, End::Start(team));
                }
            }
            // Points and the key.
            Deed::TakePoints(n) => {
                if let Some(f) = self.pick(who, id, "take points from whom?", targets, false)? {
                    self.pay(f, n);
                }
            }
            Deed::CollectPoints(most) => {
                if let Some(a) = self.pick(who, id, "whose points?", targets, false)? {
                    let most = self.points(a).min(most);
                    let numbers: Vec<u32> = (1..=most).rev().collect();
                    let n = self.pick_number(who, id, "how many?", &numbers)?;
                    self.donate(a, who, Some(n))?;
                }
            }
            Deed::SendPoints => {
                if let Some(a) = self.pick(who, id, "send its points to whom?", targets, false)? {
                    let (Some(from), Some(to)) = (self.cell(who), self.cell(a)) else {
                        return Ok(());
                    };
                    if self.gauntlet(who, from, to, value)? {
                        self.donate(who, a, None)?;
                    } else {
                        self.pawn_mut(who).points = 0;
                    }
                }
            }
            Deed::ChoosePenPal => {
                if let Some(a) = self.pick(who, id, "mark which ally?", targets, false)? {
                    self.set(who, id, self.code(a));
                }
            }
            Deed::DestroyKey(points) => {
                self.lose_key(who)?;
                if !self.team_key(team) {
                    self.pawn_mut(who).points = points;
                }
            }
            Deed::CallKey => {
                if let Some(c) = self.carrier_of(team) {
                    self.move_key(c, who)?;
                }
            }
            Deed::PassWith(n) => {
                self.offer_throw(who, n, id, None)?;
            }
            Deed::PassToSquare => {
                let cells = self.drop_cells(who, value);
                if let (Some(from), Some(to)) = (
                    self.cell(who),
                    self.pick_cell(who, id, "leave the key where?", &cells)?,
                ) {
                    if self.gauntlet(who, from, to, value)? {
                        self.pawn_mut(who).has_key = false;
                        self.mark(who, id, to, 0, None);
                    } else {
                        self.lose_key(who)?;
                    }
                }
            }
            // Markers.
            Deed::DropPoints => {
                let cells = self.empty_beside(who);
                if let Some(c) = self.pick_cell(who, id, "where?", &cells)? {
                    let n = std::mem::take(&mut self.pawn_mut(who).points);
                    self.mark(who, id, c, n, None);
                }
            }
            Deed::DropKey => {
                if let Some(cell) = self.cell(who) {
                    self.pawn_mut(who).has_key = false;
                    self.mark(who, id, cell, 0, None);
                }
            }
            Deed::MarkBeside => {
                let cells = self.empty_beside(who);
                if let Some(c) = self.pick_cell(who, id, "block which square?", &cells)? {
                    self.mark(who, id, c, 0, Some(team));
                }
            }
            Deed::MarkPlain(most) => {
                let spots = self.spots();
                if let Some(c) = self.pick_cell(who, id, "which square is safe?", &spots)? {
                    let old: Vec<usize> = (0..self.tokens.len())
                        .filter(|&i| self.tokens[i].ability == id && self.tokens[i].by == who)
                        .collect();
                    if old.len() >= most {
                        self.tokens.remove(old[0]);
                    }
                    self.mark(who, id, c, 0, None);
                }
            }
            Deed::MarkSafeForTurn(reach) => {
                let cells = self.safe_near(who, reach);
                if let Some(c) = self.pick_cell(who, id, "which square protects no one?", &cells)? {
                    self.mark(who, id, c, 0, Some(team));
                }
            }
            Deed::MarkSafe(reach) | Deed::MarkSafeOnce(reach) => {
                let cells = self.safe_near(who, reach);
                if let Some(c) = self.pick_cell(who, id, "mark which safe square?", &cells)? {
                    self.mark(who, id, c, 0, None);
                }
            }
            Deed::MarkEmpty(_) | Deed::MarkUnsafe => {
                self.tokens.retain(|t| t.ability != id || t.by != who);
                let many = match power.deed {
                    Deed::MarkEmpty(many) => many,
                    _ => 1,
                };
                for _ in 0..many {
                    let cells = self.token_cells(who, id, power.deed);
                    let text = "where does the marker go?";
                    if let Some(c) = self.pick_cell(who, id, text, &cells)? {
                        self.mark(who, id, c, 0, None);
                    }
                }
            }
            Deed::RemoveMarker => {
                let labels: Vec<String> = self
                    .tokens
                    .iter()
                    .map(|t| format!("{}: {}", t.name(), self.cell_name(t.cell)))
                    .collect();
                let i = self.pick_label(who, id, "which marker?", &labels)?;
                if i < self.tokens.len() {
                    self.tokens.remove(i);
                }
            }
            // Abilities.
            Deed::Borrow { once_per_game } => {
                if let Some(p) = self.pick(who, id, "whose ability?", targets, false)? {
                    if let Some(ability) = self.lent_by(p, once_per_game) {
                        self.borrow_ability(who, ability);
                    }
                }
            }
            Deed::SwapTeamKits => {
                let mut team: Vec<Who> = self.of(team).collect();
                if let Some(a) = self.pick(who, id, "swap whose ability?", &team, false)? {
                    team.retain(|&p| p != a);
                    if let Some(b) = self.pick(who, id, "with whose?", &team, false)? {
                        self.swap_kits(a, b);
                    }
                }
            }
            Deed::SwapKits => {
                if let Some(p) = self.pick(who, id, "swap abilities with whom?", targets, false)? {
                    self.swap_kits(who, p);
                }
            }
            Deed::Disarm => {
                if let Some(f) = self.pick(who, id, "disarm whom?", targets, false)? {
                    let end = self.next_turn(f.0);
                    self.affect(Kind::Mute, f, who, id, end);
                    self.affect(Kind::Mute, f, who, id, End::Now);
                }
            }
        }
        Ok(())
    }

    /// Uses a part of the roll now, and leaves the rest for later.
    fn split_roll(&mut self, who: Who, id: u16, rest: Rest, value: u32) -> Res {
        let numbers: Vec<u32> = (1..value).collect();
        let n = self.pick_number(who, id, "how much of it goes first?", &numbers)?;
        let mut others: Vec<Who> = self.of(who.0).filter(|&p| p != who).collect();
        others.retain(|&p| match rest {
            Rest::Ally => self.cell(p).is_some(),
            Rest::InHallway => self.inside(p),
            Rest::Itself => false,
        });
        let (other, what) = if rest == Rest::Itself {
            (Some(who), Only::Any)
        } else {
            let other = self.pick(who, id, "who uses the rest?", &others, false)?;
            (other, Only::Move)
        };
        let bind = |p: Option<Who>| Bind {
            pawn: p.map(|p| p.1),
            what,
        };
        self.rests.push((value - n, Some(bind(other))));
        self.bind = Some(bind(Some(who)));
        self.stage = Stage::Spend {
            value: n,
            bonus: false,
        };
        Ok(())
    }

    /// Rolls to pass the key to an ally chosen before.
    fn pass_blind(&mut self, who: Who, id: u16) -> Res {
        let allies = self.allies(who);
        let text = "pass the key to whom, before rolling?";
        let Some(to) = self.pick(who, id, text, &allies, true)? else {
            return Ok(());
        };
        self.fire(who, id);
        let n = self.die()?;
        self.memory.rolls += 1;
        self.roll = Some(n);
        if n == AGAIN_ROLL {
            self.sixth()?;
        }
        self.set(who, id, self.code(to));
        match self.throw_from(who, to, n) {
            Some(throw) => self.throw_key(throw)?,
            None => self.news.push(format!("rolled {n}, too short to pass")),
        }
        self.set(who, id, 0);
        self.after_action()
    }

    fn move_barrier(&mut self, who: Who, id: u16) -> Res {
        let mut ways = vec![1, -1];
        ways.retain(|&n| self.can_shift_barrier(who, n));
        let labels: Vec<String> = ways
            .iter()
            .map(|&n| if n > 0 { "Forward" } else { "Back" }.to_string())
            .collect();
        let i = self.pick_label(who, id, "which way?", &labels)?;
        let way = ways.get(i).copied().unwrap_or(1);
        let mates = self.mates(who);
        if let Some(cell) = self.cell(who).map(|c| self.shift(c, way)) {
            for p in mates.into_iter().chain([who]) {
                self.jump(p, cell, false)?;
            }
        }
        Ok(())
    }

    /// Brings a pawn out with a roll that is not a forced 5.
    fn exit_with(&mut self, who: Who, value: u32) -> Res {
        let by = if value == SPAWN_ROLL {
            None
        } else {
            self.exit_by(who, value)
        };
        self.come_out(who, false)?;
        let Some((w, id)) = by else { return Ok(()) };
        self.fire(w, id);
        if catalog::change(id, Rule::HalfFirstMove).is_some() {
            self.set(who, id, 1);
        }
        Ok(())
    }

    /// Replaces the roll in hand. Whether it was a 6, and is one now, counts.
    fn change_roll(&mut self, value: u32, counts: bool) -> Res {
        let six = self.roll == Some(AGAIN_ROLL) && !self.quiet && self.again > 0;
        if six {
            self.again -= 1;
            self.encore = false;
        }
        self.roll = Some(value);
        self.stage = Stage::Spend {
            value,
            bonus: false,
        };
        if value == AGAIN_ROLL && counts && !self.quiet {
            self.sixth()?;
        } else if value == AGAIN_ROLL {
            self.quiet = true;
        }
        Ok(())
    }

    fn push_foe(&mut self, who: Who, id: u16, targets: &[Who], steps: i64) -> Res {
        let text = format!("move which foe {}?", steps.abs());
        if let Some(f) = self.pick(who, id, &text, targets, false)? {
            self.hop((who, id), f, steps, false)?;
        }
        Ok(())
    }

    fn start_is_free(&self, who: Who) -> bool {
        self.on_cell(self.start(who.0)).len() < SQUARE_CAPACITY
    }

    fn pick_team(&mut self, who: Who, id: u16) -> Res<Option<usize>> {
        let teams: Vec<usize> = self.others(who.0).collect();
        let labels: Vec<String> = teams.iter().map(|t| format!("Player {}", t + 1)).collect();
        let i = self.pick_label(who, id, "which player?", &labels)?;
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
        for foe in foes {
            self.dueled = true;
            let (ours, theirs) = (self.die()?, self.die()?);
            let player = foe.0 + 1;
            if theirs >= ours {
                self.news
                    .push(format!("lost the duel {ours}–{theirs} to player {player}"));
                return Ok(false);
            }
            self.news.push(format!(
                "won the duel {ours}–{theirs} against player {player}"
            ));
        }
        Ok(true)
    }

    /// The empty squares next to a pawn.
    fn empty_beside(&self, who: Who) -> Vec<usize> {
        let Some(cell) = self.cell(who) else {
            return Vec::new();
        };
        let mut cells = vec![self.shift(cell, 1), self.shift(cell, -1)];
        cells.retain(|&c| self.on_cell(c).is_empty());
        cells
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
    fn token_cells(&self, who: Who, id: u16, deed: Deed) -> Vec<usize> {
        let alone = !matches!(deed, Deed::MarkEmpty(2..));
        let taken = |c: usize| {
            self.tokens
                .iter()
                .any(|t| t.cell == c && !(alone && (t.ability, t.by) == (id, who)))
        };
        (0..self.ring())
            .filter(|&c| {
                !taken(c)
                    && self.on_cell(c).is_empty()
                    && !(deed == Deed::MarkUnsafe && self.is_safe(c))
            })
            .collect()
    }

    fn can_shift_barrier(&self, who: Who, way: i64) -> bool {
        self.cell(who).is_some_and(|c| {
            let next = self.shift(c, way);
            self.on_cell(next).is_empty() && self.can_stop(who, next)
        })
    }

    /// A pawn has another ability until the end of the turn.
    fn borrow_ability(&mut self, who: Who, ability: u16) {
        let mut kit = self.kit(who).to_vec();
        if !kit.contains(&ability) {
            kit.push(ability);
            self.set_kit(who, kit);
            self.spent.remove(&(who, ability));
            self.loans.push((who, ability));
        }
    }

    /// What was borrowed goes back.
    pub(super) fn return_loans(&mut self) {
        for (who, ability) in std::mem::take(&mut self.loans) {
            let mut kit = self.kit(who).to_vec();
            kit.retain(|&id| id != ability);
            self.set_kit(who, kit);
        }
    }

    fn swap_kits(&mut self, a: Who, b: Who) {
        let (kit_a, kit_b) = (self.kit(a).to_vec(), self.kit(b).to_vec());
        self.set_kit(a, kit_b);
        self.set_kit(b, kit_a);
    }
}
