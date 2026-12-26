//! Before the first turn: the draft of the abilities, and what some of them do
//! then.

use super::*;

/// The draft: the teams pick in turn, one ability at a time, until each pawn
/// has one. An ability that was picked cannot be picked again.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Draft {
    /// Who picks next, and after them.
    queue: Vec<usize>,
    /// Abilities nobody can pick any more.
    taken: BTreeSet<u16>,
    /// The next one is not picked, but banned.
    banning: bool,
    /// Players who picked an extra one, to keep the best four.
    spare: Vec<usize>,
    /// The draft and the abilities of every pawn before each pick that a person
    /// made, to go back to. Matches saved before there was one do not have it.
    #[serde(default)]
    history: Vec<(Draft, Vec<Vec<Vec<u16>>>)>,
}

impl Draft {
    pub fn player(&self) -> usize {
        self.queue.first().copied().unwrap_or(0)
    }

    pub fn is_taken(&self, ability: u16) -> bool {
        self.taken.contains(&ability)
    }

    pub fn taken(&self) -> impl Iterator<Item = u16> + '_ {
        self.taken.iter().copied()
    }

    #[cfg(test)]
    pub(super) fn forbid(&mut self, ability: u16) {
        self.taken.insert(ability);
    }

    /// true if the next ability is taken out of the game instead of picked.
    pub fn is_banning(&self) -> bool {
        self.banning
    }
}

impl Match {
    /// A game that starts with the draft.
    pub fn with_draft(board: Board) -> Self {
        let mut game = Self::new(board);
        let players = game.pawns.len();
        game.stage = Stage::Draft;
        game.turns[0] = 0;
        game.draft.queue = (0..players * game.pawn_count())
            .map(|i| i % players)
            .collect();
        game
    }

    /// true if the player picking has an ability in every pawn: this one would
    /// replace another, and can be left.
    pub fn is_spare_pick(&self) -> bool {
        self.stage == Stage::Draft
            && !self.draft.banning
            && self.kits[self.draft.player()].iter().all(|k| !k.is_empty())
    }

    /// Picks an ability for a pawn of the player whose pick it is, or bans it.
    /// Does nothing if it is taken or the pawn already has one.
    pub fn pick_ability(&mut self, pawn: usize, ability: u16, die: Die) {
        let known = (1..=catalog::COUNT).contains(&usize::from(ability));
        let spare = self.is_spare_pick();
        if self.stage != Stage::Draft
            || !known
            || self.draft.is_taken(ability)
            || pawn >= self.pawn_count()
        {
            return;
        }
        let player = self.draft.player();
        if self.draft.banning {
            self.keep_draft();
            self.draft.taken.insert(ability);
            self.draft.banning = false;
            return self.end_draft(die);
        }
        if !self.kits[player][pawn].is_empty() && !spare {
            return;
        }
        self.keep_draft();
        self.draft.taken.insert(ability);
        self.set_kit((player, pawn), vec![ability]);
        self.draft.queue.remove(0);
        let queue = &mut self.draft.queue;
        match ability {
            // Its next pick is now.
            957 => {
                if let Some(i) = queue.iter().position(|&p| p == player) {
                    queue.remove(i);
                    queue.insert(0, player);
                }
            }
            958 => {
                queue.insert(0, player);
                self.draft.banning = true;
            }
            973 if !self.draft.spare.contains(&player) => {
                queue.push(player);
                self.draft.spare.push(player);
            }
            _ => {}
        }
        self.last_say();
        self.end_draft(die);
    }

    /// Leaves an extra pick.
    pub fn skip_pick(&mut self, die: Die) {
        if self.is_spare_pick() {
            self.keep_draft();
            self.draft.queue.remove(0);
            self.end_draft(die);
        }
    }

    /// Keeps the draft as it is, if a person is about to pick.
    fn keep_draft(&mut self) {
        if !self.is_automatic(self.draft.player()) {
            let history = std::mem::take(&mut self.draft.history);
            let before = (self.draft.clone(), self.kits.clone());
            self.draft.history = history;
            self.draft.history.push(before);
        }
    }

    /// true if there is a pick to take back. The one that ends the draft cannot
    /// be: the match has started.
    pub fn can_undo_pick(&self) -> bool {
        self.stage == Stage::Draft && !self.draft.history.is_empty()
    }

    /// Takes back the last pick, ban or skip that a person made, and what the
    /// automatic players picked after it. It is that person's pick again.
    pub fn undo_pick(&mut self) {
        if !self.can_undo_pick() {
            return;
        }
        let mut history = std::mem::take(&mut self.draft.history);
        if let Some((draft, kits)) = history.pop() {
            self.draft = Draft { history, ..draft };
            self.kits = kits;
            self.learn();
        }
    }

    /// The team with that ability makes its last pick after all the others.
    fn last_say(&mut self) {
        let Some(&(player, _)) = self.any(969).first() else {
            return;
        };
        let queue = &mut self.draft.queue;
        let left = queue.iter().filter(|&&p| p == player).count();
        if let (1, Some(i)) = (left, queue.iter().position(|&p| p == player)) {
            if !self.draft.banning {
                queue.remove(i);
                queue.push(player);
            }
        }
    }

    fn end_draft(&mut self, die: Die) {
        // The pick that a ban held back is over with it.
        let full = |game: &Self, p: usize| game.kits[p].iter().all(|k| !k.is_empty());
        if !self.draft.banning {
            while let Some(&next) = self.draft.queue.first() {
                let extra = self.draft.spare.contains(&next);
                if !full(self, next) || extra {
                    break;
                }
                self.draft.queue.remove(0);
            }
        }
        if self.draft.queue.is_empty() {
            self.draft.history.clear();
            self.stage = Stage::Roll;
            self.go(Todo::Start, die);
        }
    }

    /// Every ability nobody picked, banned or has.
    pub(super) fn unpicked(&self) -> Vec<u16> {
        (1..=catalog::COUNT as u16)
            .filter(|id| !self.draft.is_taken(*id))
            .collect()
    }

    /// Asks for one of them, and takes it.
    pub(super) fn pick_unpicked(&mut self, who: Who, id: u16) -> Res<Option<u16>> {
        let free = self.unpicked();
        let picked = self.pick_from(who, id, "pick its new ability", &free)?;
        self.draft.taken.extend(picked);
        Ok(picked)
    }

    /// What some abilities do before the first turn.
    pub(super) fn set_up(&mut self) -> Res {
        // Those about abilities go first: they can bring more of the others.
        for w in self.any(956) {
            let free = self.unpicked();
            let i = self.random(free.len())?;
            if let Some(&id) = free.get(i) {
                self.fire(w, 956);
                self.draft.taken.insert(id);
                self.set_kit(w, vec![id]);
                self.set(w, 956, 1);
            }
        }
        for w in self.any(970) {
            let mut ids: Vec<u16> = self
                .others(w.0)
                .flat_map(|p| self.kits[p].concat())
                .collect();
            ids.retain(|&id| id != 970);
            if let Some(id) = self.pick_from(w, 970, "copy which ability?", &ids)? {
                self.fire(w, 970);
                self.set_kit(w, vec![id]);
            }
        }
        for w in self.any(965) {
            let others: Vec<Who> = self.of(w.0).filter(|&p| p != w).collect();
            if let Some(p) = self.pick(w, 965, "change whose ability?", &others, true)? {
                self.fire(w, 965);
                if let Some(id) = self.pick_unpicked(w, 965)? {
                    self.set_kit(p, vec![id]);
                }
            }
        }
        for w in self.any(991) {
            let team: Vec<Who> = self.of(w.0).collect();
            let Some(ours) = self.pick(w, 991, "trade whose ability?", &team, true)? else {
                continue;
            };
            let foes: Vec<Who> = self.all_pawns().filter(|p| p.0 != w.0).collect();
            if let Some(theirs) = self.pick(w, 991, "for whose?", &foes, true)? {
                let (a, b) = (
                    self.kits[ours.0][ours.1].clone(),
                    self.kits[theirs.0][theirs.1].clone(),
                );
                let text = format!("trade {} for {}?", self.kit_name(&b), self.kit_name(&a));
                if self.may(theirs, 991, &text)? {
                    self.fire(w, 991);
                    self.set_kit(ours, b);
                    self.set_kit(theirs, a);
                }
            }
        }
        for w in self.any(976) {
            let allies: Vec<Who> = self
                .of(w.0)
                .filter(|&p| p != w && !self.own(p, 976))
                .collect();
            if let Some(a) = self.pick(w, 976, "copy whose ability?", &allies, false)? {
                self.fire(w, 976);
                let kit = self.kits[a.0][a.1].clone();
                self.set_kit(w, kit);
            }
        }
        for w in self.any(986) {
            let allies: Vec<Who> = self.of(w.0).filter(|&p| p != w).collect();
            if let Some(a) = self.pick(w, 986, "whose ability does it take?", &allies, false)? {
                self.fire(w, 986);
                let mut kit = std::mem::take(&mut self.kits[a.0][a.1]);
                kit.insert(0, 986);
                self.set_kit(w, kit);
            }
        }
        // What is chosen at the start.
        for w in self.any(140) {
            let sides: Vec<u32> = (1..=6).collect();
            let n = self.pick_number(w, 140, "pick its number", &sides)?;
            self.set(w, 140, i64::from(n));
        }
        for w in self.any(214) {
            let foes: Vec<Who> = self.all_pawns().filter(|p| p.0 != w.0).collect();
            if let Some(f) = self.pick(w, 214, "pick its nemesis", &foes, false)? {
                self.set(w, 214, self.code(f));
            }
        }
        for w in self.any(218) {
            let teams: Vec<usize> = self.others(w.0).collect();
            let labels: Vec<String> = teams.iter().map(|t| format!("Player {}", t + 1)).collect();
            let i = self.pick_label(w, 218, "pick the team of its feud", &labels)?;
            self.set(w, 218, teams.get(i).map_or(0, |&t| t as i64 + 1));
        }
        for id in [594, 915] {
            for w in self.any(id) {
                let allies: Vec<Who> = self.of(w.0).filter(|&p| p != w).collect();
                if let Some(a) = self.pick(w, id, "pick its partner", &allies, false)? {
                    self.set(w, id, self.code(a));
                }
            }
        }
        // Squares.
        for w in self.any(959) {
            let cells: Vec<usize> = (0..self.ring()).filter(|&c| !self.is_safe(c)).collect();
            if let Some(c) = self.pick_cell(w, 959, "which square is safe?", &cells)? {
                self.fire(w, 959);
                self.mark(w, 959, c, 0, None);
            }
        }
        for w in self.any(966) {
            let mut cells = self.quarter(w.0);
            cells.retain(|&c| !self.is_safe(c));
            if let Some(c) =
                self.pick_cell(w, 966, "which square is safe for your pawns?", &cells)?
            {
                self.fire(w, 966);
                self.mark(w, 966, c, 0, None);
            }
        }
        // Who starts, and from where.
        for w in self.any(955).into_iter().take(1) {
            self.fire(w, 955);
            self.turn = w.0;
        }
        let players = self.pawns.len();
        let last = (self.turn + players - 1) % players;
        for (id, more) in [(953, 0), (962, 1), (964, 1), (967, 0)] {
            for w in self.any(id) {
                if id == 967 && w.0 != last {
                    continue;
                }
                self.fire(w, id);
                self.enter_at(w, 0);
                if more > 0 {
                    let mut others = self.homebodies(w.0);
                    others.retain(|&p| p != w);
                    if let Some(p) =
                        self.pick(w, id, "who starts on the board too?", &others, false)?
                    {
                        self.enter_at(p, 0);
                    }
                }
                if id == 964 {
                    self.skips[w.0] += 1;
                }
            }
        }
        for w in self.any(972) {
            let mut cells = self.quarter(w.0);
            cells.retain(|&c| self.is_safe(c) && self.on_cell(c).len() < SQUARE_CAPACITY);
            if let Some(c) = self.pick_cell(w, 972, "where does it start?", &cells)? {
                self.fire(w, 972);
                self.enter_at(w, self.progress_after_exit(w, c));
            }
        }
        // The first turn, or the one after a team that misses it.
        while self.skips[self.turn] > 0 {
            self.skips[self.turn] -= 1;
            self.turns[self.turn] += 1;
            self.turn = (self.turn + 1) % players;
        }
        self.news_player = self.turn;
        Ok(())
    }

    /// The squares of a player's row.
    fn quarter(&self, player: usize) -> Vec<usize> {
        let row = self.ring() / self.pawns.len();
        (player * row..(player + 1) * row).collect()
    }

    /// Puts a pawn on the board before the game, if there is room.
    fn enter_at(&mut self, who: Who, progress: usize) {
        if self.at_home(who) && self.pawns_at(who.0, progress, None).len() < SQUARE_CAPACITY {
            self.put(who, Some(progress), &[]);
        }
    }

    /// The name of a marker for a player: some are a secret.
    pub fn token_name(&self, token: &Token, player: usize) -> &'static str {
        let seer = self.any(996).iter().any(|w| w.0 == player);
        match token.ability {
            945 if (seer || token.by.0 == player) && token.n == 0 => "Shell Game (fake)",
            945 if seer || token.by.0 == player => "Shell Game (real)",
            id => catalog::get(id).name,
        }
    }

    /// true while only the owner of a pawn knows its ability.
    pub fn is_secret(&self, who: Who, player: usize) -> bool {
        let seer = self.any(996).iter().any(|w| w.0 == player);
        self.var(who, 956) == 1 && who.0 != player && !seer
    }
}
