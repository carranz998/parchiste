//! What there is on the board, and which abilities work.
//!
//! Squares are numbered along the ring, in the direction of play. `on`, `any`,
//! `hall`, `den` and `goal` give who changes a rule by where they are: on the
//! track, anywhere, in the hallway, at home before coming out, and at the goal.
//! `own` and `has` say if a pawn does, anywhere or on the track. They leave out
//! the abilities that do not work now: used up, silenced or in other
//! circumstances than the ones they need.

use crate::board::Board;

use super::catalog::AbilityRef;
use super::changes::{Change, Marker, Rule, When};
use super::effects::{Effect, End, Kind, Token};
use super::model::{Pawn, Stage, Who, AGAIN_ROLL, FULL_WORTH, TEAM};
use super::turn_state::Only;
use super::Match;

/// A [`Change`] at work: whose it is and the ability it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Source {
    pub(super) who: Who,
    pub(super) ability: AbilityRef,
    pub(super) n: i64,
    pub(super) reach: usize,
}

impl Source {
    pub(super) fn by(self) -> (Who, AbilityRef) {
        (self.who, self.ability)
    }

    /// `n` for points and dice.
    pub(super) fn count(self) -> u32 {
        self.n as u32
    }
}

impl Match {
    // The players.

    pub fn is_automatic(&self, player: usize) -> bool {
        self.automatic.contains(&player)
    }

    /// Who has to do something: answer, pick an ability or play.
    pub fn to_act(&self) -> usize {
        match self.asking() {
            Some(ask) => ask.player,
            None if self.stage == Stage::Draft => self.draft.player(),
            None => self.turn,
        }
    }

    /// Counts one more thing that an automatic player does in this turn, and
    /// returns how many there are.
    pub fn count_choice(&mut self) -> u32 {
        self.now.memory.choices += 1;
        self.now.memory.choices
    }

    // The pawns.

    /// Pawns of each player.
    pub fn pawn_count(&self) -> usize {
        self.board.pawn_count()
    }

    /// The pawns of the player whose turn it is.
    pub fn team(&self) -> &[Pawn] {
        &self.pawns[self.turn]
    }

    pub(super) fn all_pawns(&self) -> impl Iterator<Item = Who> {
        let (players, pawns) = (0..self.pawns.len(), self.pawn_count());
        players.flat_map(move |player| (0..pawns).map(move |pawn| (player, pawn)))
    }

    pub(super) fn pawn(&self, who: Who) -> Pawn {
        self.pawns[who.0][who.1]
    }

    pub(super) fn pawn_mut(&mut self, who: Who) -> &mut Pawn {
        &mut self.pawns[who.0][who.1]
    }

    pub(super) fn of(&self, player: usize) -> impl Iterator<Item = Who> {
        (0..self.pawn_count()).map(move |pawn| (player, pawn))
    }

    /// The pawns of a player on the track.
    pub(super) fn team_on(&self, player: usize) -> Vec<Who> {
        self.of(player)
            .filter(|&p| self.cell(p).is_some())
            .collect()
    }

    /// The other pawns of its team on the track.
    pub(super) fn allies(&self, who: Who) -> Vec<Who> {
        let mut team = self.team_on(who.0);
        team.retain(|&p| p != who);
        team
    }

    /// Every pawn of another player on the track.
    pub(super) fn foes(&self, player: usize) -> Vec<Who> {
        self.all_pawns()
            .filter(|&p| p.0 != player && self.cell(p).is_some())
            .collect()
    }

    pub(super) fn foes_near(&self, who: Who, reach: usize) -> Vec<Who> {
        let mut foes = self.foes(who.0);
        foes.retain(|&f| self.near(who, f, reach));
        foes
    }

    pub(super) fn allies_near(&self, who: Who, reach: usize) -> Vec<Who> {
        let mut allies = self.allies(who);
        allies.retain(|&a| self.near(who, a, reach));
        allies
    }

    pub(super) fn at_home(&self, who: Who) -> bool {
        self.pawn(who).progress.is_none()
    }

    pub(super) fn homebodies(&self, player: usize) -> Vec<Who> {
        self.of(player).filter(|&p| self.at_home(p)).collect()
    }

    pub(super) fn at_goal(&self, who: Who) -> bool {
        self.pawn(who).progress == Some(self.board.trip_length())
    }

    /// true if a pawn has done a full lap since it came out: only then can it
    /// build the key.
    pub fn has_lapped(&self, who: Who) -> bool {
        let pawn = self.pawn(who);
        pawn.lapped || (pawn.behind == 0 && pawn.progress.is_some_and(|p| p >= self.ring()))
    }

    /// What [`Pawn::lapped`] and [`Pawn::behind`] are after a pawn changes place.
    /// It can go past the end of the lap and into the next one. A jump or a swap
    /// goes the shortest way.
    pub(super) fn laps_after(&self, who: Who, to: Option<usize>, path: &[usize]) -> (bool, u32) {
        let (ring, entry) = (self.ring(), self.board.entry_steps());
        let mut lapped = self.has_lapped(who);
        let mut behind = self.pawn(who).behind;
        let mut at = self.pawn(who).progress;
        for next in path.iter().copied().chain(to) {
            if let Some(from) = at.filter(|&from| from.max(next) <= entry) {
                let walked = next.abs_diff(from);
                if ring.abs_diff(walked) < walked {
                    behind = if next > from {
                        behind + 1
                    } else {
                        behind.saturating_sub(1)
                    };
                }
                // Sent back to its start, not walking.
                if next == 0 && from > 1 {
                    behind = 0;
                }
            }
            lapped |= behind == 0 && next >= ring;
            at = Some(next);
        }
        (lapped, if lapped { 0 } else { behind })
    }

    /// Pawns of a player at the goal.
    pub(super) fn homes(&self, player: usize) -> usize {
        self.of(player).filter(|&p| self.at_goal(p)).count()
    }

    pub(super) fn points(&self, who: Who) -> u32 {
        self.pawn(who).points
    }

    pub(super) fn has_key(&self, who: Who) -> bool {
        self.pawn(who).has_key
    }

    pub(super) fn is_loaded(&self, who: Who) -> bool {
        self.has_key(who) || self.points(who) > 0
    }

    pub(super) fn carrier_of(&self, player: usize) -> Option<Who> {
        self.of(player).find(|&p| self.has_key(p))
    }

    pub(super) fn team_key(&self, player: usize) -> bool {
        self.carrier_of(player).is_some()
    }

    // The teams.

    pub(super) fn others(&self, player: usize) -> impl Iterator<Item = usize> {
        (0..self.pawns.len()).filter(move |&p| p != player)
    }

    /// true if a team has fewer pawns at the goal than every other.
    pub(super) fn is_last(&self, player: usize) -> bool {
        self.others(player)
            .all(|p| self.homes(p) > self.homes(player))
    }

    // The squares.

    pub(super) fn ring(&self) -> usize {
        self.board.ring_length()
    }

    /// The square of the track a pawn is on, if it is on the track.
    pub(super) fn cell(&self, who: Who) -> Option<usize> {
        self.board.track_index(who.0, self.pawn(who).progress?)
    }

    pub(super) fn start(&self, player: usize) -> usize {
        self.board.track_index(player, 0).unwrap_or(0)
    }

    /// The square where a player's hallway begins.
    pub(super) fn gate(&self, player: usize) -> usize {
        self.board
            .track_index(player, self.board.entry_steps())
            .unwrap_or(0)
    }

    pub(super) fn is_start(&self, cell: usize) -> bool {
        (0..self.pawns.len()).any(|p| self.start(p) == cell)
    }

    /// The square some steps after another, or before it.
    pub(super) fn shift(&self, cell: usize, steps: i64) -> usize {
        (cell as i64 + steps).rem_euclid(self.ring() as i64) as usize
    }

    /// Steps forward from one square to another.
    pub(super) fn dist(&self, from: usize, to: usize) -> usize {
        (to + self.ring() - from) % self.ring()
    }

    /// Steps between two squares, the shortest way.
    pub(super) fn gap(&self, a: usize, b: usize) -> usize {
        self.dist(a, b).min(self.dist(b, a))
    }

    /// true if two pawns are on the track within some steps.
    pub(super) fn near(&self, a: Who, b: Who, reach: usize) -> bool {
        matches!((self.cell(a), self.cell(b)), (Some(a), Some(b)) if self.gap(a, b) <= reach)
    }

    pub(super) fn near_cell(&self, who: Who, cell: usize, reach: usize) -> bool {
        self.cell(who).is_some_and(|c| self.gap(c, cell) <= reach)
    }

    pub(super) fn next_to(&self, a: Who, b: Who) -> bool {
        self.near(a, b, 1) && self.cell(a) != self.cell(b)
    }

    pub(super) fn with(&self, a: Who, b: Who) -> bool {
        a != b && self.cell(a).is_some() && self.cell(a) == self.cell(b)
    }

    /// Steps forward from a pawn to another, on the track.
    pub(super) fn ahead(&self, a: Who, b: Who) -> Option<usize> {
        Some(self.dist(self.cell(a)?, self.cell(b)?))
    }

    pub(super) fn on_cell(&self, cell: usize) -> Vec<Who> {
        self.all_pawns()
            .filter(|&p| self.cell(p) == Some(cell))
            .collect()
    }

    pub(super) fn is_lone(&self, who: Who) -> bool {
        self.cell(who).is_some_and(|c| self.on_cell(c).len() == 1)
    }

    /// Allies that share its square.
    pub(super) fn mates(&self, who: Who) -> Vec<Who> {
        let mut allies = self.allies(who);
        allies.retain(|&a| self.with(a, who));
        allies
    }

    /// The steps from its start of a pawn on some square: of the laps it could
    /// be in, the nearest to the one it is in.
    pub(super) fn progress_on(&self, who: Who, cell: usize) -> usize {
        let first = self.dist(self.start(who.0), cell);
        let now = self.pawn(who).progress.unwrap_or(0);
        let second = first + self.ring();
        if second <= self.board.entry_steps() && second.abs_diff(now) < first.abs_diff(now) {
            second
        } else {
            first
        }
    }

    /// The pawns on the square that is at `progress` for a player, in its
    /// hallway too, except `mover`.
    pub(super) fn pawns_at(&self, player: usize, progress: usize, mover: Option<Who>) -> Vec<Who> {
        let square = self.board.cell_at(player, progress);
        self.all_pawns()
            .filter(|&p| Some(p) != mover)
            .filter(|&p| {
                let progress = self.pawn(p).progress;
                progress.is_some_and(|at| self.board.cell_at(p.0, at) == square)
            })
            .collect()
    }

    /// Two pawns of one team on a square block it. The carrier never does,
    /// unless an ability says so.
    pub(super) fn is_barrier(&self, pawns: &[Who]) -> bool {
        match *pawns {
            [a, b] => {
                let blocks = |p| !self.has_key(p) || self.has(p, Rule::CarrierWall).is_some();
                a.0 == b.0 && blocks(a) && blocks(b)
            }
            _ => false,
        }
    }

    /// true if a pawn is in a barrier, on the track or in its hallway.
    pub(super) fn in_block(&self, who: Who) -> bool {
        let progress = self.pawn(who).progress;
        progress.is_some_and(|at| {
            !self.at_goal(who) && self.is_barrier(&self.pawns_at(who.0, at, None))
        })
    }

    /// What a roll is worth to a team, to move, bank or pass: a 6 is a 7 when
    /// it has no pawns at home.
    pub fn roll_worth(&self, player: usize, value: u32) -> u32 {
        if value == AGAIN_ROLL && self.homebodies(player).is_empty() {
            FULL_WORTH
        } else {
            value
        }
    }

    pub(super) fn barrier_on(&self, cell: usize) -> Option<[Who; 2]> {
        match self.on_cell(cell)[..] {
            [a, b] if self.is_barrier(&[a, b]) => Some([a, b]),
            _ => None,
        }
    }

    /// true for a safe square, with the ones abilities add and remove.
    pub(super) fn is_safe(&self, cell: usize) -> bool {
        (self.board.is_safe(cell) || self.is_marked(cell, Marker::Safe))
            && !self.is_marked(cell, Marker::Unsafe)
    }

    pub(super) fn on_safe(&self, who: Who) -> bool {
        self.cell(who).is_some_and(|c| self.is_safe(c))
    }

    /// The nearest safe square ahead, or behind.
    pub(super) fn next_safe(&self, cell: usize, step: i64) -> Option<usize> {
        (1..self.ring() as i64)
            .map(|n| self.shift(cell, n * step))
            .find(|&c| self.is_safe(c))
    }

    /// The pawn of a team behind all the others on the track.
    pub(super) fn is_rear(&self, who: Who) -> bool {
        let at = self.pawn(who).progress;
        !self.allies(who).is_empty() && self.allies(who).iter().all(|&a| self.pawn(a).progress > at)
    }

    /// true if it and two allies are on three squares in a row.
    pub(super) fn in_line(&self, who: Who) -> bool {
        let Some(at) = self.cell(who) else {
            return false;
        };
        let has = |n: i64| {
            let cell = self.shift(at, n);
            self.allies(who).iter().any(|&a| self.cell(a) == Some(cell))
        };
        (has(1) && has(2)) || (has(-1) && has(1)) || (has(-1) && has(-2))
    }

    /// true if it and two allies are all within some steps of each other.
    pub(super) fn in_formation(&self, who: Who, reach: usize) -> bool {
        let close = self.allies_near(who, reach);
        close
            .iter()
            .any(|&a| close.iter().any(|&b| a != b && self.near(a, b, reach)))
    }

    // The abilities.

    /// Its abilities, the ones that do not work now too.
    pub fn kit(&self, who: Who) -> &[AbilityRef] {
        self.abilities.kit(who)
    }

    /// The ability of a pawn that changes a rule, even if it does not work now.
    pub(super) fn holds(&self, who: Who, rule: Rule) -> Option<AbilityRef> {
        if !self.abilities.change(rule) {
            return None;
        }
        let mut kit = self.kit(who).iter().copied();
        kit.find(|&ability| ability.change(rule).is_some())
    }

    /// true while a pawn's abilities do nothing.
    pub(super) fn is_mute(&self, who: Who) -> bool {
        self.under(Kind::Mute, who)
            || (self.abilities.change(Rule::Dazzle)
                && self
                    .foes(who.0)
                    .iter()
                    .any(|&f| self.holds(f, Rule::Dazzle).is_some() && self.next_to(f, who)))
    }

    /// true if a pawn can use an ability of its own now, wherever it is: it also
    /// needs the points it costs.
    pub(super) fn works(&self, who: Who, ability: AbilityRef) -> bool {
        self.kit(who).contains(&ability)
            && !self.abilities.is_spent(who, ability)
            && self.points(who) >= self.price(ability)
            && !self.is_mute(who)
    }

    /// Adds to `found` how a pawn's abilities change a rule now.
    fn find(&self, who: Who, rule: Rule, found: &mut Vec<Source>) {
        for &ability in self.kit(who) {
            let changes = ability.parts.changes;
            let works = |c: &&Change| {
                c.rule == rule
                    && self.works(who, ability)
                    && c.when.iter().all(|&w| self.is_when(w, who))
            };
            found.extend(changes.iter().filter(works).map(|c| Source {
                who,
                ability,
                n: c.n,
                reach: c.reach,
            }));
        }
    }

    /// Adds the team-shared changes of a pawn to a recipient's rules.
    fn find_shared(&self, holder: Who, recipient: Who, rule: Rule, found: &mut Vec<Source>) {
        if self.cell(holder).is_none() {
            return;
        }
        for &ability in self.kit(holder) {
            let Some(change) = ability.change(rule).filter(|change| {
                change.team && change.when.iter().all(|&w| self.is_when(w, recipient))
            }) else {
                continue;
            };
            if self.works(holder, ability) {
                found.push(Source {
                    who: holder,
                    ability,
                    n: change.n,
                    reach: change.reach,
                });
            }
        }
    }

    /// Every change that applies to a pawn now, wherever its source is.
    pub(super) fn all_own(&self, who: Who, rule: Rule) -> Vec<Source> {
        let mut found = Vec::new();
        if self.abilities.change(rule) {
            // Shared effects take precedence when a rule selects only one source.
            for ally in self.allies(who) {
                self.find_shared(ally, who, rule, &mut found);
            }
            self.find(who, rule, &mut found);
        }
        found
    }

    /// How a pawn changes a rule now, wherever it is.
    pub(super) fn own(&self, who: Who, rule: Rule) -> Option<Source> {
        self.all_own(who, rule).first().copied()
    }

    /// How a pawn on the track changes a rule now.
    pub(super) fn has(&self, who: Who, rule: Rule) -> Option<Source> {
        self.cell(who).and_then(|_| self.own(who, rule))
    }

    /// Everyone who changes a rule now, by ability.
    pub(super) fn any(&self, rule: Rule) -> Vec<Source> {
        let mut found = Vec::new();
        if self.abilities.change(rule) {
            for who in self.all_pawns() {
                self.find(who, rule, &mut found);
            }
            found.sort_by_key(|s| s.ability);
        }
        found
    }

    /// Those a player used before and are still to do something, even if they
    /// could not be used again now.
    pub(super) fn armed(&self, rule: Rule) -> Vec<Source> {
        let mut found = Vec::new();
        if self.abilities.change(rule) {
            for who in self.all_pawns() {
                for &ability in self.kit(who) {
                    if let Some(c) = ability.change(rule).filter(|_| self.var(who, ability) != 0) {
                        found.push(Source {
                            who,
                            ability,
                            n: c.n,
                            reach: c.reach,
                        });
                    }
                }
            }
        }
        found
    }

    fn any_if(&self, rule: Rule, test: impl Fn(Who) -> bool) -> Vec<Source> {
        let mut found = self.any(rule);
        found.retain(|s| test(s.who));
        found
    }

    pub(super) fn on(&self, rule: Rule) -> Vec<Source> {
        self.any_if(rule, |p| self.cell(p).is_some())
    }

    pub(super) fn goal(&self, rule: Rule) -> Vec<Source> {
        self.any_if(rule, |p| self.at_goal(p))
    }

    /// Those of a team, anywhere.
    pub(super) fn ours(&self, team: usize, rule: Rule) -> impl Iterator<Item = Source> {
        self.any_if(rule, |p| p.0 == team).into_iter()
    }

    /// Those of a team on the track.
    pub(super) fn ours_on(&self, team: usize, rule: Rule) -> impl Iterator<Item = Source> {
        self.any_if(rule, |p| p.0 == team && self.cell(p).is_some())
            .into_iter()
    }

    /// Those of the other teams on the track.
    pub(super) fn theirs_on(&self, team: usize, rule: Rule) -> impl Iterator<Item = Source> {
        self.any_if(rule, |p| p.0 != team && self.cell(p).is_some())
            .into_iter()
    }

    /// true if a pawn is in some circumstance.
    pub(super) fn is_when(&self, when: When, who: Who) -> bool {
        let team = who.0;
        match when {
            When::Carrier => self.has_key(who),
            When::NotCarrier => !self.has_key(who),
            When::Unloaded => !self.is_loaded(who),
            When::PointsBetween(least, most) => (least..=most).contains(&self.points(who)),
            When::Unshielded => !self.under(Kind::Shield, who),
            When::OnSafe => self.on_safe(who),
            When::InLine => self.in_line(who),
            When::Rear => self.is_rear(who),
            When::OnlyOne => self.team_on(team) == [who],
            When::TeamKeyless => !self.team_key(team),
            When::AllyCarrier => self
                .carrier_of(team)
                .is_some_and(|c| c != who && self.cell(c).is_some()),
            When::OneLeft => self.homes(team) + 1 == self.pawn_count(),
            When::LastTeam => self.is_last(team),
            When::TurnStart => self.is_turn_start(),
            When::NotBetweenRolls => self.stage != Stage::Roll || self.is_turn_start(),
        }
    }

    /// true before the first roll of a turn.
    fn is_turn_start(&self) -> bool {
        self.stage == Stage::Roll && self.now.memory.rolls == 0 && self.now.sixes == 0
    }

    // The markers.

    /// true if there is a marker that does something on a square.
    pub(super) fn is_marked(&self, cell: usize, marker: Marker) -> bool {
        self.tokens
            .iter()
            .any(|t| t.cell == cell && t.marker() == Some(marker))
    }

    /// The marker of a team that does something on a square.
    pub(super) fn team_marker(&self, team: usize, cell: usize, marker: Marker) -> Option<Token> {
        self.tokens
            .iter()
            .find(|t| t.cell == cell && t.by.0 == team && t.marker() == Some(marker))
            .copied()
    }

    pub(super) fn var(&self, who: Who, ability: AbilityRef) -> i64 {
        self.abilities.var(who, ability)
    }

    pub(super) fn set(&mut self, who: Who, ability: AbilityRef, n: i64) {
        self.abilities.set_var(who, ability, n);
    }

    /// A pawn as a number an ability can remember. Never 0.
    pub(super) fn code(&self, who: Who) -> i64 {
        (who.0 * self.pawn_count() + who.1 + 1) as i64
    }

    /// Notes that an ability did something: its pawn pays for it, it is told, and
    /// it counts for its limit.
    pub(super) fn fire(&mut self, who: Who, ability: AbilityRef) {
        self.pay(who, self.price(ability));
        self.tell(who, ability);
    }

    /// The same for what an ability left on the board, already paid for.
    pub(super) fn tell(&mut self, who: Who, ability: AbilityRef) {
        #[cfg(test)]
        self.fired.insert(ability);
        self.abilities.spend(who, ability);
    }

    /// true if the roll in hand cannot be spent on a pawn in some way.
    pub(super) fn is_bound(&self, who: Who, action: Only) -> bool {
        self.now.bind.is_some_and(|b| {
            let other = b.pawn.is_some_and(|p| p != who.1);
            let kind = match b.what {
                Only::Any => false,
                Only::Move | Only::Pass => b.what != action,
                Only::NoMove => action == Only::Move,
                Only::NoBank => action == Only::Any,
                Only::NoPass => action == Only::Pass,
            };
            other || kind
        })
    }

    // The effects.

    pub(super) fn is_active(&self, effect: &Effect) -> bool {
        match effect.end {
            End::Turn(player, turn) => self.turn == player && self.turns[player] == turn,
            _ => true,
        }
    }

    pub(super) fn effect(&self, kind: Kind, who: Who) -> Option<&Effect> {
        self.effects.iter().find(|e| {
            e.kind == kind && (e.who == who || e.who == (who.0, TEAM)) && self.is_active(e)
        })
    }

    pub(super) fn under(&self, kind: Kind, who: Who) -> bool {
        self.effect(kind, who).is_some()
    }

    pub(super) fn affect(&mut self, kind: Kind, who: Who, by: Who, ability: AbilityRef, end: End) {
        self.effects.push(Effect {
            kind,
            who,
            by,
            ability,
            end,
        });
    }

    /// Their next turn: the one after this if it is theirs.
    pub(super) fn next_turn(&self, player: usize) -> End {
        End::Turn(player, self.turns[player] + 1)
    }

    // The names.

    /// A pawn's number, from 1. No other pawn of the same colour has it, even
    /// when there are so many players that some share a colour.
    pub fn number(&self, player: usize, pawn: usize) -> usize {
        Board::same_color_before(player) * self.pawn_count() + pawn + 1
    }

    /// The number of a pawn of the player whose turn it is.
    pub(super) fn name(&self, who: Who) -> usize {
        self.number(who.0, who.1)
    }

    /// How to call a pawn when talking to a player.
    pub(super) fn label(&self, who: Who, to: usize) -> String {
        let name = self.name(who);
        if who.0 == to {
            format!("Pawn {name}")
        } else {
            format!("Pawn {name} of player {}", who.0 + 1)
        }
    }

    pub(super) fn cell_name(&self, cell: usize) -> String {
        let (column, row) = self.board.track_square(cell);
        format!("Row {}, square {}", row + 1, column + 1)
    }
}
