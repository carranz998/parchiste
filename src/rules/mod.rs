//! The rules of the Parchís key variant: whose turn it is, where the pawns are,
//! what a roll can be spent on and what comes of it.
//!
//! A pawn enters its hallway only while it carries its team's key, and each key
//! opens it once. A team builds a key by banking [`KEY_POINTS`] points of dice
//! on a pawn that has done a full lap. So a roll buys one action: a move, a bank
//! or a pass of the key.
//!
//! Every pawn can also have an ability, drafted before the first turn. Each
//! changes one rule, so their code is where that rule is: [`moves`] for the
//! movement, [`landing`] for where it ends, [`capture`], [`points`] for banking and the key, [`pass`],
//! [`turn`] for the rolls and the ends of a turn, [`uses`] for the ones the
//! player starts, and [`setup`] for the draft. Abilities are named by their
//! number in [`catalog`]. When an ability has a choice, the match stops with a
//! question, for any player: see [`ask`]. The teams that nobody plays by hand are
//! in [`auto`].
//!
//! This module draws nothing and rolls nothing: [`crate::game`] hands it the
//! dice and shows the result.

mod ask;
mod auto;
mod capture;
pub mod catalog;
mod landing;
mod moves;
mod pass;
mod points;
mod query;
mod save;
mod setup;
pub mod tags;
mod turn;
mod uses;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::board::Board;
pub use ask::Choice;
use ask::{Paused, Res};
use catalog::Limit;
use moves::Plan;
pub use setup::Draft;

/// The roll that brings a pawn out.
pub const SPAWN_ROLL: u32 = 5;
/// The roll that gives another one.
const AGAIN_ROLL: u32 = 6;
/// What an [`AGAIN_ROLL`] is worth to a team with no pawns at home.
const FULL_WORTH: u32 = 7;
/// This many [`AGAIN_ROLL`]s in one turn send the last pawn used home.
const AGAIN_LIMIT: u32 = 3;
/// N: the points that make a key.
pub const KEY_POINTS: u32 = 15;
/// Squares to move after capturing a pawn.
const CAPTURE_BONUS: u32 = 20;
/// Squares to move after getting a pawn to the goal.
const GOAL_BONUS: u32 = 10;
/// The most pawns on one square, except the goal.
const SQUARE_CAPACITY: usize = 2;
/// Pawns of a player in the tests, unless they say otherwise.
#[cfg(test)]
pub const PAWN_COUNT: usize = 4;
/// In place of a pawn's number, for what affects a whole team.
const TEAM: usize = usize::MAX;

/// A pawn: its player and its place in the team.
pub type Who = (usize, usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pawn {
    /// Steps from its start square (see [`Board::advance`]); `None` at home.
    pub progress: Option<usize>,
    /// Points banked on it. Only some abilities let it hold [`KEY_POINTS`].
    pub points: u32,
    /// true for the carrier. A team has at most one, but for one ability.
    pub has_key: bool,
    /// true once it has done a full lap since it came out: see
    /// [`Match::has_lapped`].
    pub lapped: bool,
    /// Times it went back past its start before its first lap: the squares up to
    /// its start again are not a lap.
    pub behind: u32,
}

/// Every pawn, by player. All have the same number, [`Match::pawn_count`].
pub type Pawns = Vec<Vec<Pawn>>;

/// Something the player whose turn it is can do, on their own pawns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Spends the roll, or a bonus, to move a pawn.
    Move(usize),
    /// Spends the roll to add its value as points to a pawn.
    Bank(usize),
    /// Spends the roll to send the key to a pawn.
    Pass(usize),
    /// Gives a pawn's key, or else all its points, to one on the same square.
    /// Free.
    Give { from: usize, to: usize },
    /// Stops waiting for a free action when there is nothing else to do.
    Continue,
    /// Rolls, when an ability could be used first.
    Roll,
    /// Moves a pawn in another way, thanks to an ability.
    Step {
        pawn: usize,
        ability: u16,
        to: usize,
    },
    /// Uses a pawn's ability. Ability 0 brings the pawn out.
    Use { pawn: usize, ability: u16 },
}

/// What the game waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// The abilities, before the first turn.
    Draft,
    /// A roll.
    Roll,
    /// An action that spends `value`: the roll, or a bonus, which only moves.
    Spend { value: u32, bonus: bool },
    /// The end of the turn, which the player can put off for free actions.
    End,
    /// Nothing: the player whose turn it is has won.
    Over,
}

/// One pawn changing place, to animate it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Walk {
    pub player: usize,
    pub pawn: usize,
    /// Every place it walks through, as [`Pawn::progress`], the last one too.
    /// Empty when it flies out of home, back to it or anywhere.
    pub path: Vec<usize>,
    /// Every pawn, before and after.
    pub before: Pawns,
    pub after: Pawns,
}

/// Rolls one die.
pub type Die<'a> = &'a mut dyn FnMut() -> u32;

/// A marker an ability left on a square of the track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    /// The ability it belongs to.
    pub ability: u16,
    pub by: Who,
    /// Its square, along the ring.
    pub cell: usize,
    /// Points on it, or whatever else the ability counts.
    n: u32,
    /// It goes when this player's turn starts.
    until: Option<usize>,
}

/// A move of 20 or 10 still due.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Bonus {
    n: u32,
    /// The pawn that earned it.
    earner: usize,
    /// For a capture, not for the goal.
    capture: bool,
    /// Only the earner can use it.
    own: bool,
}

/// What an effect does while it lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Kind {
    /// Nobody captures it.
    Shield,
    NoMove,
    NoBank,
    NoPass,
    NoGive,
    /// It cannot come out.
    NoExit,
    /// It comes out on any roll.
    AnyExit,
    /// It blocks like a barrier.
    Wall,
    /// It can be captured on safe squares, by the team of who marked it.
    Marked,
    /// Also from one square away.
    Prey,
    /// Its team's gate is shut.
    Shut,
    /// It cannot use its ability.
    Mute,
    /// It goes through barriers.
    Through,
    /// The squares next to it are closed to foes.
    Closed,
    /// Its duel rolls are higher.
    Strong,
    /// It gives and gets points from afar.
    Rally,
    /// It moves backward.
    Backward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum End {
    /// When this player's turn starts.
    Start(usize),
    /// It only works in one turn of a player, by its number.
    Turn(usize, u32),
    /// With the turn in progress.
    Now,
    Never,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Effect {
    kind: Kind,
    who: Who,
    by: Who,
    ability: u16,
    end: End,
}

/// What is only known for the turn in progress.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct TurnMemory {
    /// Every die of the turn, duels included.
    dice: Vec<u32>,
    /// There was a 6.
    six: bool,
    /// Turn rolls so far.
    rolls: u32,
    /// Pawns a roll was used on.
    used: BTreeSet<usize>,
    moved: BTreeSet<usize>,
    captors: BTreeSet<usize>,
    /// Where the team was.
    start: Vec<Option<usize>>,
    /// Passes so far.
    passes: u32,
    /// The next pass skips its duels.
    clear_pass: bool,
    /// The next duel is won.
    won_duel: bool,
    /// Extra squares of the next pass.
    pass_reach: u32,
    /// What was done at the end of the turn is done.
    ended: bool,
    /// Things an automatic player has done.
    choices: u32,
}

/// A roll that can only be spent in some way.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Bind {
    /// Only on this pawn, if any.
    pawn: Option<usize>,
    what: Only,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Only {
    Any,
    Move,
    Pass,
    NoMove,
    NoBank,
    NoPass,
}

/// A game in progress.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Match {
    /// Not saved: see [`Match::placed_on`].
    #[serde(skip)]
    pub board: Arc<Board>,
    pub pawns: Pawns,
    /// The player whose turn it is, or the winner once the game is over.
    pub turn: usize,
    /// The last roll, whoever rolled it.
    pub roll: Option<u32>,
    pub stage: Stage,
    /// The pawn clicked last, of the player whose turn it is.
    pub selected: Option<usize>,
    /// true once the selected pawn has been clicked with a roll to spend, so
    /// the next click on it moves it.
    pub confirming: bool,
    /// true if there was a duel since the last roll or action.
    pub dueled: bool,
    pub draft: Draft,
    /// The players that play by themselves.
    pub automatic: BTreeSet<usize>,
    /// The markers on the board.
    pub tokens: Vec<Token>,
    /// The moves still due for captures and goals, and the one being used.
    bonuses: Vec<Bonus>,
    bonus: Option<Bonus>,
    /// [`AGAIN_ROLL`]s in this turn.
    again: u32,
    /// The last roll gives another.
    encore: bool,
    /// More rolls due, and whether their 6s are just a number.
    extra: Vec<bool>,
    quiet: bool,
    /// The pawn last moved, banked on or passed the key to in this turn.
    last_used: Option<usize>,
    /// What came of the last roll or action, and whose it was.
    news: Vec<String>,
    news_player: usize,
    /// Walks of the last action, and those of the ones before it.
    walks: Vec<Walk>,
    older: Vec<Walk>,
    /// Each pawn's abilities.
    kits: Vec<Vec<Vec<u16>>>,
    /// The abilities in `kits`, one bit each, to rule the others out fast.
    known: [u64; 16],
    /// Abilities that cannot be used again yet.
    #[serde(with = "save::pairs")]
    spent: BTreeMap<(Who, u16), Limit>,
    /// What an ability remembers of its pawn.
    #[serde(with = "save::pairs")]
    vars: BTreeMap<(Who, u16), i64>,
    effects: Vec<Effect>,
    memory: TurnMemory,
    bind: Option<Bind>,
    /// A roll to add to the next one, and how to spend it.
    held: Option<(u32, Bind)>,
    /// Parts of a roll still to spend.
    rests: Vec<(u32, Option<Bind>)>,
    /// Abilities pawns only have until the end of the turn.
    loans: Vec<(Who, u16)>,
    /// Moves a foe has just undone, which cannot be repeated.
    barred: Vec<(usize, usize)>,
    /// Turns each player has started.
    turns: Vec<u32>,
    /// Turns each player will miss.
    skips: Vec<u32>,
    /// Players with a turn out of order.
    extra_turns: Vec<usize>,
    /// Who goes after the extra turns.
    following: Option<usize>,
    /// Each player's last roll.
    last_rolls: Vec<Option<u32>>,
    keys_built: Vec<u32>,
    /// What each team's next key costs, if it is cheaper.
    next_cost: Vec<Option<u32>>,
    /// What foes add to it.
    surcharge: Vec<u32>,
    /// The question that stops the match.
    paused: Option<Box<Paused>>,
    /// The dice and answers of the action in progress, and how many it used.
    log: Vec<u32>,
    cursor: usize,
    /// Moves inside moves, to stop two markers from bouncing a pawn for ever.
    depth: u32,
    /// Bonuses that wait for their player's next turn.
    late: Vec<(usize, Bonus)>,
    /// Walks of the action in progress already shown.
    shown: usize,
    /// Every ability that did something, for the tests.
    #[cfg(test)]
    #[serde(skip)]
    pub fired: BTreeSet<u16>,
}

/// What a player did, to do it again with more answers.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Todo {
    Start,
    Roll(u32),
    Act(Action),
}

impl Action {
    /// true for what the rules allow without abilities.
    fn is_plain(self) -> bool {
        !matches!(self, Self::Use { .. } | Self::Step { .. })
    }
}

impl Match {
    /// A game without abilities.
    pub fn new(board: Board) -> Self {
        let (players, pawns) = (board.player_count(), board.pawn_count());
        let mut turns = vec![0; players];
        turns[0] = 1;
        Self {
            pawns: vec![vec![Pawn::default(); pawns]; players],
            board: Arc::new(board),
            turn: 0,
            roll: None,
            stage: Stage::Roll,
            selected: None,
            confirming: false,
            dueled: false,
            draft: Draft::default(),
            automatic: BTreeSet::new(),
            tokens: Vec::new(),
            bonuses: Vec::new(),
            bonus: None,
            again: 0,
            encore: false,
            extra: Vec::new(),
            quiet: false,
            last_used: None,
            news: Vec::new(),
            news_player: 0,
            walks: Vec::new(),
            older: Vec::new(),
            kits: vec![vec![Vec::new(); pawns]; players],
            known: [0; 16],
            spent: BTreeMap::new(),
            vars: BTreeMap::new(),
            effects: Vec::new(),
            memory: TurnMemory {
                start: vec![None; pawns],
                ..TurnMemory::default()
            },
            bind: None,
            held: None,
            rests: Vec::new(),
            loans: Vec::new(),
            barred: Vec::new(),
            turns,
            skips: vec![0; players],
            extra_turns: Vec::new(),
            following: None,
            last_rolls: vec![None; players],
            keys_built: vec![0; players],
            next_cost: vec![None; players],
            surcharge: vec![0; players],
            paused: None,
            log: Vec::new(),
            cursor: 0,
            shown: 0,
            depth: 0,
            late: Vec::new(),
            #[cfg(test)]
            fired: BTreeSet::new(),
        }
    }

    /// Takes the walks since the last call, in order.
    pub fn take_walks(&mut self) -> Vec<Walk> {
        let mut walks = std::mem::take(&mut self.older);
        let mut new = self.walks.split_off(self.shown.min(self.walks.len()));
        if self.paused.is_some() {
            // The whole action is done again after the answer.
            self.shown += new.len();
        } else {
            self.shown = 0;
            self.walks.clear();
        }
        walks.append(&mut new);
        walks
    }

    // What the player does.

    /// Applies a roll. Does nothing unless one is due.
    pub fn roll(&mut self, value: u32, die: Die) {
        if self.stage == Stage::Roll && self.paused.is_none() {
            self.go(Todo::Roll(value), die);
        }
    }

    /// Does an action. Does nothing if it is not one of the possible ones.
    pub fn act(&mut self, action: Action, die: Die) {
        let possible = self.paused.is_none()
            && match action {
                Action::Continue => self.can_continue(),
                Action::Roll => self.stage == Stage::Roll,
                _ => self.options().contains(&action) || self.extras().contains(&action),
            };
        if possible {
            self.go(Todo::Act(action), die);
        }
    }

    /// Selects a pawn, or moves it if it was the last one clicked since there
    /// is a roll to spend.
    pub fn click(&mut self, pawn: usize, die: Die) {
        if self.paused.is_some() {
            return;
        }
        let again = self.confirming && self.selected == Some(pawn);
        if again && self.destination(pawn).is_some() {
            self.act(Action::Move(pawn), die);
        } else if self.is_selectable(pawn) {
            self.selected = Some(pawn);
            self.confirming = matches!(self.stage, Stage::Spend { .. });
        }
    }

    // What the player can do.

    /// The actions the pending roll or bonus can be spent on.
    pub fn options(&self) -> Vec<Action> {
        let Stage::Spend { value, bonus } = self.stage else {
            return Vec::new();
        };
        let mut options = Vec::new();
        for pawn in 0..self.pawn_count() {
            let who = (self.turn, pawn);
            for plan in self.plans(who, value, bonus) {
                let action = match plan.by {
                    0 => Action::Move(pawn),
                    ability => Action::Step {
                        pawn,
                        ability,
                        to: plan.to,
                    },
                };
                if !options.contains(&action) {
                    options.push(action);
                }
            }
            if !bonus && self.can_bank(who, value) {
                options.push(Action::Bank(pawn));
            }
            if !bonus && self.throw_to(who, value).is_some() {
                options.push(Action::Pass(pawn));
            }
            options.extend(self.uses_of(who, false));
        }
        // Only its own moves, until the pawn that goes first has moved.
        if let Some(first) = self.goes_first() {
            let own = |o: &Action| matches!(o, Action::Move(p) | Action::Step { pawn: p, .. } if *p == first);
            if options.iter().any(own) {
                options.retain(own);
            }
        }
        // A 6 has to break a barrier, if one of its pawns can move.
        if value == AGAIN_ROLL && !bonus {
            let breaks = |p: usize| self.in_block((self.turn, p));
            if options
                .iter()
                .any(|o| matches!(*o, Action::Move(p) if breaks(p)))
            {
                options.retain(
                    |o| matches!(*o, Action::Move(p) | Action::Step { pawn: p, .. } if breaks(p)),
                );
            }
        }
        options
    }

    /// The options that use a pawn. A pass uses the pawn it starts from.
    pub fn options_of(&self, pawn: usize) -> Vec<Action> {
        let mut options = self.options();
        options.retain(|option| match *option {
            Action::Move(p) | Action::Bank(p) => p == pawn,
            Action::Step { pawn: p, .. } | Action::Use { pawn: p, .. } => p == pawn,
            _ => self.pawns[self.turn][pawn].has_key,
        });
        options
    }

    /// Everything that can be done now for free, in any order.
    pub fn extras(&self) -> Vec<Action> {
        let mut extras = self.gifts();
        if !matches!(self.stage, Stage::Over | Stage::Draft) {
            for pawn in 0..self.pawn_count() {
                extras.extend(self.uses_of((self.turn, pawn), true));
            }
        }
        extras
    }

    /// true while the game only waits in case the player does something free.
    pub fn can_continue(&self) -> bool {
        match self.stage {
            Stage::End => true,
            // What an ability adds can always be left.
            Stage::Spend { .. } => self.options().iter().all(|o| !o.is_plain()),
            Stage::Roll | Stage::Over | Stage::Draft => false,
        }
    }

    /// true if the player can use an ability before rolling, so the dice waits
    /// for them.
    pub fn may_wait(&self) -> bool {
        self.stage == Stage::Roll
            && self.extras().iter().any(
                |a| matches!(a, Action::Use { ability, .. } if catalog::BEFORE_ROLL.contains(ability)),
            )
    }

    /// Where the pending roll or bonus takes a pawn, or `None` if it cannot
    /// move.
    pub fn destination(&self, pawn: usize) -> Option<usize> {
        let Stage::Spend { value, bonus } = self.stage else {
            return None;
        };
        let plans = self.plans((self.turn, pawn), value, bonus);
        plans.first().filter(|p| p.by == 0).map(|p| p.to)
    }

    /// true if a click on a pawn does something: with a roll to spend, for the
    /// pawns it can be spent on; before the roll, for the pawns on their way.
    pub fn is_selectable(&self, pawn: usize) -> bool {
        match self.stage {
            Stage::Spend { .. } => !self.options_of(pawn).is_empty(),
            Stage::Roll => self.team()[pawn]
                .progress
                .is_some_and(|p| p < self.board.trip_length()),
            Stage::End | Stage::Over | Stage::Draft => false,
        }
    }

    // What comes of it.

    fn perform(&mut self, todo: Todo) -> Res {
        self.depth = 0;
        // An amplified ability has been used.
        self.vars.retain(|&(_, id), n| id != 984 || *n == 1);
        match todo {
            Todo::Start => {
                self.start_news();
                self.set_up()?;
                self.begin()?;
            }
            Todo::Roll(value) => {
                self.start_news();
                self.rolled(value)?;
            }
            Todo::Act(action) => {
                self.start_news();
                match action {
                    Action::Give { from, to } => {
                        self.give((self.turn, from), (self.turn, to))?;
                        // What the selected pawn can do may have changed.
                        self.reselect();
                    }
                    Action::Continue if self.stage == Stage::End => self.next_player()?,
                    Action::Continue => self.waste()?,
                    Action::Roll => {
                        let value = self.die()?;
                        self.rolled(value)?;
                    }
                    Action::Use { pawn, ability } if self.is_free(ability) => {
                        self.do_use((self.turn, pawn), ability)?;
                        self.reselect();
                    }
                    _ => self.spend(action)?,
                }
            }
        }
        self.run()
    }

    fn start_news(&mut self) {
        self.news.clear();
        self.news_player = self.turn;
        self.dueled = false;
    }

    fn reselect(&mut self) {
        self.confirming = false;
        self.selected = self.selected.filter(|&pawn| self.is_selectable(pawn));
    }

    fn wait_to_spend(&mut self, value: u32, bonus: bool) {
        self.stage = Stage::Spend { value, bonus };
        // A pawn selected before the roll stays so, if it can use it.
        self.reselect();
    }

    /// Goes on until the player has something to choose.
    fn run(&mut self) -> Res {
        loop {
            // A free action could have brought the last pawn to the goal.
            if self.has_won() {
                self.win();
                return Ok(());
            }
            let idle = self.extras().is_empty();
            match (self.stage, &self.options()[..]) {
                (Stage::Spend { .. }, []) if idle => self.waste()?,
                // Nothing to choose: it is done without asking.
                (Stage::Spend { .. }, &[only]) if idle && only.is_plain() => self.spend(only)?,
                (Stage::End, _) if idle => self.next_player()?,
                _ => return Ok(()),
            }
        }
    }

    /// Loses the pending roll or bonus.
    fn waste(&mut self) -> Res {
        if let Stage::Spend { value, bonus } = self.stage {
            self.news.push(if bonus {
                format!("can't move the extra {value}")
            } else {
                format!("rolled {value} and can't move")
            });
        }
        self.after_action()
    }

    /// Spends the pending roll or bonus on one of the [`Match::options`].
    fn spend(&mut self, action: Action) -> Res {
        let Stage::Spend { value, bonus } = self.stage else {
            return Ok(());
        };
        self.selected = None;
        let done = match action {
            Action::Move(pawn) => self.move_by((self.turn, pawn), 0, None, value, bonus)?,
            Action::Step { pawn, ability, to } => {
                self.move_by((self.turn, pawn), ability, Some(to), value, bonus)?
            }
            Action::Bank(pawn) => {
                self.last_used = Some(pawn);
                self.memory.used.insert(pawn);
                self.bank((self.turn, pawn), value)?;
                true
            }
            Action::Pass(to) => {
                if let Some(throw) = self.throw_to((self.turn, to), value) {
                    self.throw_key(throw)?;
                }
                true
            }
            Action::Use { pawn, ability } => {
                self.memory.used.insert(pawn);
                self.do_use((self.turn, pawn), ability)?
            }
            _ => false,
        };
        if done {
            // The same roll again, for another kind of action.
            for w in self.any(132) {
                if w.0 == self.turn && self.var(w, 132) == 1 && !bonus {
                    self.set(w, 132, 0);
                    let what = match action {
                        Action::Bank(_) => Only::NoBank,
                        Action::Pass(_) => Only::NoPass,
                        _ => Only::NoMove,
                    };
                    self.rests.push((value, Some(Bind { pawn: None, what })));
                }
            }
            self.after_action()
        } else {
            // A foe stopped it, or only changed the roll: it is still there.
            self.reselect();
            Ok(())
        }
    }

    /// Moves a pawn with the pending roll or bonus. false if a foe stopped it,
    /// so the roll is still there.
    fn move_by(
        &mut self,
        who: Who,
        ability: u16,
        to: Option<usize>,
        value: u32,
        bonus: bool,
    ) -> Res<bool> {
        let mut plans = self.plans(who, value, bonus).into_iter();
        let same = |p: &Plan| p.by == ability && to.is_none_or(|to| p.to == to);
        let Some(plan) = plans.find(same) else {
            return Ok(true);
        };
        let from = plan.from;
        let to = plan.to;
        let worth = if bonus {
            value
        } else {
            self.roll_worth(who.0, value)
        };
        self.news.push(format!("moved {worth}"));
        self.last_used = Some(who.1);
        self.memory.used.insert(who.1);
        let plan = self.second_die(plan)?;
        if self.travel(plan)? {
            return Ok(true);
        }
        self.barred.push((who.1, to));
        debug_assert!(self.pawns[who.0][who.1].progress.is_some() || from == 0);
        Ok(false)
    }

    /// Changes a pawn's place and records it. Going home, it loses all it has.
    fn put(&mut self, who: Who, to: Option<usize>, path: &[usize]) {
        let before = self.pawns.clone();
        let (lapped, behind) = self.laps_after(who, to, path);
        let moved = &mut self.pawns[who.0][who.1];
        match to {
            Some(_) => {
                moved.progress = to;
                moved.lapped = lapped;
                moved.behind = behind;
            }
            None => *moved = Pawn::default(),
        }
        if before[who.0][who.1].progress == to {
            return;
        }
        self.walks.push(Walk {
            player: who.0,
            pawn: who.1,
            path: path.to_vec(),
            before,
            after: self.pawns.clone(),
        });
    }

    /// What comes after an action: the win, a bonus, another roll or the end of
    /// the turn.
    fn after_action(&mut self) -> Res {
        self.bind = None;
        self.bonus = None;
        self.barred.clear();
        self.confirming = false;
        if self.has_won() {
            self.win();
            return Ok(());
        }
        if let Some(bonus) = self.bonuses.pop() {
            return self.start_bonus(bonus);
        }
        if let Some((value, bind)) = self.rests.pop() {
            self.bind = bind;
            self.wait_to_spend(value, false);
            return Ok(());
        }
        if self.next_roll() {
            return Ok(());
        }
        if self.again == AGAIN_LIMIT && self.roll == Some(AGAIN_ROLL) && !self.quiet {
            // Once, even if the turn goes on.
            self.again += 1;
            self.punish()?;
        }
        if !self.memory.ended {
            self.memory.ended = true;
            self.finish_turn()?;
        }
        // Either could give more to do.
        if let Some(bonus) = self.bonuses.pop() {
            return self.start_bonus(bonus);
        }
        if !self.next_roll() {
            self.stage = Stage::End;
            self.selected = None;
        }
        Ok(())
    }

    /// Waits for the next roll of this turn, if there is one.
    fn next_roll(&mut self) -> bool {
        if std::mem::take(&mut self.encore) {
            self.quiet = false;
        } else if let Some(quiet) = self.extra.pop() {
            self.quiet = quiet;
        } else {
            return false;
        }
        self.stage = Stage::Roll;
        true
    }

    fn has_won(&self) -> bool {
        self.stage != Stage::Draft && self.homes(self.turn) == self.pawn_count()
    }

    fn win(&mut self) {
        self.stage = Stage::Over;
        self.selected = None;
        self.confirming = false;
    }

    // What to tell the players.

    /// What happened and what to do next, in one line.
    pub fn message(&self) -> String {
        let player = self.turn + 1;
        let next = match (&self.paused, self.stage) {
            (Some(paused), _) => paused.ask.text.clone(),
            (_, Stage::Over) => return format!("Player {player} wins!"),
            (_, Stage::Draft) => {
                format!("Player {}, pick an ability", self.draft.player() + 1)
            }
            (_, Stage::Roll) if self.roll.is_none() && self.turns.iter().sum::<u32>() <= 1 => {
                format!("Player {player} starts. A {SPAWN_ROLL} brings a pawn out")
            }
            (_, Stage::Roll) if self.memory.rolls > 0 => format!("Player {player} rolls again"),
            (_, Stage::Roll) => format!("Player {player}'s turn"),
            (_, Stage::Spend { value, .. }) if self.is_automatic(self.turn) => {
                format!("Player {player} decides what to do with the {value}")
            }
            (_, Stage::End) if self.is_automatic(self.turn) => {
                format!("Player {player} ends the turn")
            }
            (_, Stage::End) => {
                let abilities = self
                    .extras()
                    .iter()
                    .any(|a| matches!(a, Action::Use { .. }));
                let what = if abilities {
                    "use an ability"
                } else {
                    "give points or the key"
                };
                format!("Player {player}, {what}, or end the turn")
            }
            (_, Stage::Spend { value, bonus }) => self.ask_to_spend(value, bonus),
        };
        if self.news.is_empty() {
            next
        } else {
            let news = self.news.join(", ");
            format!("Player {} {news}. {next}", self.news_player + 1)
        }
    }

    fn ask_to_spend(&self, value: u32, bonus: bool) -> String {
        let player = self.turn + 1;
        if self.can_continue() {
            return if self.options().is_empty() {
                format!("Player {player} can't use {value}: do one of the free actions, or go on")
            } else {
                format!("Player {player}, use an ability with the {value}, or go on")
            };
        }
        let other = if bonus { "" } else { ", choose an action" };
        match self.selected {
            Some(pawn) if self.destination(pawn).is_none() => {
                format!("Player {player}, choose an action or pick another pawn")
            }
            Some(_) => {
                let clicks = if self.confirming { "again" } else { "twice" };
                format!(
                    "Player {player}, pick it {clicks} to move {value}{other} or pick another pawn"
                )
            }
            None if bonus => format!("Player {player}, pick a pawn to move {value} extra squares"),
            None => format!("Player {player}, pick a pawn to spend the {value} on"),
        }
    }
}

#[cfg(test)]
mod ability_tests;
#[cfg(test)]
mod auto_tests;
#[cfg(test)]
mod tests;
