//! What there is on the board, and which abilities work.
//!
//! Squares are numbered along the ring, in the direction of play. `on`, `any`,
//! `hall`, `den` and `goal` give the pawns with an ability by where they are:
//! on the track, anywhere, in the hallway, at home before coming out, and at
//! the goal. They leave out those that cannot use it now.

use super::*;

impl Match {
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

    pub(super) fn inside(&self, who: Who) -> bool {
        let entry = self.board.entry_steps();
        self.pawn(who).progress.is_some_and(|p| p > entry) && !self.at_goal(who)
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

    /// true if a team has more pawns at the goal than every other.
    pub(super) fn is_leading(&self, player: usize) -> bool {
        self.others(player)
            .all(|p| self.homes(p) < self.homes(player))
    }

    /// true if a team has fewer pawns out than every other.
    pub(super) fn is_late(&self, player: usize) -> bool {
        let out = |p| self.pawn_count() - self.homebodies(p).len();
        self.others(player).all(|p| out(p) > out(player))
    }

    /// true once a team has all its pawns but one at the goal, or all.
    pub(super) fn is_finishing(&self, player: usize) -> bool {
        self.homes(player) + 1 >= self.pawn_count()
    }

    /// The same for some foe.
    pub(super) fn foe_finishing(&self, player: usize) -> bool {
        self.others(player).any(|p| self.is_finishing(p))
    }

    /// Rounds that are over.
    pub(super) fn round(&self) -> u32 {
        let started = self.turns.iter().min().copied().unwrap_or(0);
        self.turns[self.turn].max(started).saturating_sub(1)
    }

    // The squares.

    pub(super) fn ring(&self) -> usize {
        self.board.ring_length()
    }

    /// The square of the track a pawn is on, if it is on the track.
    pub(super) fn cell(&self, who: Who) -> Option<usize> {
        self.board.track_index(who.0, self.pawn(who).progress?)
    }

    #[cfg(test)]
    pub(super) fn on_track(&self, player: usize, pawn: usize) -> Option<usize> {
        self.cell((player, pawn))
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
            [a, b] => a.0 == b.0 && [a, b].iter().all(|&p| !self.has_key(p) || self.has(p, 455)),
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
        let token = |ids: &[u16]| {
            self.tokens
                .iter()
                .any(|t| t.cell == cell && ids.contains(&t.ability))
        };
        (self.board.is_safe(cell) || token(&[292, 959])) && !token(&[311, 293])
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

    /// The pawn of a team farthest along on the track, or the one behind all.
    pub(super) fn is_first(&self, who: Who) -> bool {
        let at = self.pawn(who).progress;
        !self.allies(who).is_empty() && self.allies(who).iter().all(|&a| self.pawn(a).progress < at)
    }

    pub(super) fn is_rear(&self, who: Who) -> bool {
        let at = self.pawn(who).progress;
        !self.allies(who).is_empty() && self.allies(who).iter().all(|&a| self.pawn(a).progress > at)
    }

    /// true if no other pawn is within some steps.
    pub(super) fn is_alone(&self, who: Who, reach: usize) -> bool {
        self.all_pawns()
            .all(|p| p == who || !self.near(who, p, reach))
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

    /// true if it and two allies are all within six steps of each other.
    pub(super) fn in_formation(&self, who: Who) -> bool {
        let close = self.allies_near(who, 6);
        close
            .iter()
            .any(|&a| close.iter().any(|&b| a != b && self.near(a, b, 6)))
    }

    // The abilities.

    pub(super) fn learn(&mut self) {
        self.known = [0; 16];
        for &id in self.kits.iter().flatten().flatten() {
            self.known[usize::from(id) / 64] |= 1 << (id % 64);
        }
    }

    pub(super) fn set_kit(&mut self, who: Who, kit: Vec<u16>) {
        self.kits[who.0][who.1] = kit;
        self.learn();
    }

    fn is_known(&self, id: u16) -> bool {
        self.known[usize::from(id) / 64] >> (id % 64) & 1 == 1
    }

    pub(super) fn holds(&self, who: Who, id: u16) -> bool {
        self.is_known(id) && self.kits[who.0][who.1].contains(&id)
    }

    /// Its abilities, the ones that do not work now too.
    pub fn kit(&self, who: Who) -> &[u16] {
        self.kits.get(who.0).map_or(&[], |team| &team[who.1])
    }

    /// true while a pawn's abilities do nothing.
    pub(super) fn is_mute(&self, who: Who) -> bool {
        self.under(Kind::Mute, who)
            || (self.is_known(1004)
                && self
                    .foes(who.0)
                    .iter()
                    .any(|&f| self.holds(f, 1004) && self.next_to(f, who)))
    }

    /// true if a pawn can use an ability now, wherever it is.
    pub(super) fn own(&self, who: Who, id: u16) -> bool {
        self.holds(who, id) && !self.spent.contains_key(&(who, id)) && !self.is_mute(who)
    }

    /// true if a pawn on the track can use an ability now.
    pub(super) fn has(&self, who: Who, id: u16) -> bool {
        self.holds(who, id) && self.cell(who).is_some() && self.own(who, id)
    }

    pub(super) fn any(&self, id: u16) -> Vec<Who> {
        if !self.is_known(id) {
            return Vec::new();
        }
        self.all_pawns().filter(|&p| self.own(p, id)).collect()
    }

    pub(super) fn on(&self, id: u16) -> Vec<Who> {
        let mut pawns = self.any(id);
        pawns.retain(|&p| self.cell(p).is_some());
        pawns
    }

    pub(super) fn hall(&self, id: u16) -> Vec<Who> {
        let mut pawns = self.any(id);
        pawns.retain(|&p| self.inside(p));
        pawns
    }

    pub(super) fn den(&self, id: u16) -> Vec<Who> {
        let mut pawns = self.any(id);
        pawns.retain(|&p| self.at_home(p));
        pawns
    }

    pub(super) fn goal(&self, id: u16) -> Vec<Who> {
        let mut pawns = self.any(id);
        pawns.retain(|&p| self.at_goal(p));
        pawns
    }

    pub(super) fn var(&self, who: Who, id: u16) -> i64 {
        self.vars.get(&(who, id)).copied().unwrap_or(0)
    }

    pub(super) fn set(&mut self, who: Who, id: u16, n: i64) {
        if n == 0 {
            self.vars.remove(&(who, id));
        } else {
            self.vars.insert((who, id), n);
        }
    }

    /// A pawn as a number an ability can remember. Never 0.
    pub(super) fn code(&self, who: Who) -> i64 {
        (who.0 * self.pawn_count() + who.1 + 1) as i64
    }

    pub(super) fn decode(&self, code: i64) -> Option<Who> {
        let id = usize::try_from(code - 1).ok()?;
        Some((id / self.pawn_count(), id % self.pawn_count()))
    }

    /// A number of an ability, doubled if another one amplifies it.
    pub(super) fn amp(&self, who: Who, n: i64) -> i64 {
        if self.vars.contains_key(&(who, 984)) {
            n * 2
        } else {
            n
        }
    }

    /// Notes that an ability did something: it is told, and counts for its
    /// limit.
    pub(super) fn fire(&mut self, who: Who, id: u16) {
        if id == 0 {
            return;
        }
        #[cfg(test)]
        self.fired.insert(id);
        if self.vars.contains_key(&(who, 984)) {
            self.vars.insert((who, 984), 2);
        }
        if id != 956 {
            // A secret ability is one no more.
            self.vars.remove(&(who, 956));
        }
        let ability = catalog::get(id);
        if let Some(limit) = ability.limit {
            self.spent.insert((who, id), limit);
        }
        let news = if who.0 == self.news_player {
            format!("used {}", ability.name)
        } else {
            format!("player {} used {}", who.0 + 1, ability.name)
        };
        if self.news.last() != Some(&news) {
            self.news.push(news);
        }
    }

    /// true if the roll in hand cannot be spent on a pawn in some way.
    pub(super) fn is_bound(&self, who: Who, action: Only) -> bool {
        self.bind.is_some_and(|b| {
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

    pub(super) fn affect(&mut self, kind: Kind, who: Who, by: Who, ability: u16, end: End) {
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

    /// true if foe abilities do nothing to a pawn.
    pub(super) fn is_proof(&self, who: Who) -> bool {
        self.own(who, 981)
            || (self.has(who, 302) && self.on_safe(who))
            || self
                .on(1002)
                .iter()
                .any(|&w| w.0 == who.0 && self.with(w, who))
            || self
                .tokens
                .iter()
                .any(|t| t.ability == 948 && t.by.0 == who.0 && self.near_cell(who, t.cell, 3))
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
