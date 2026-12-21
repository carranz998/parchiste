//! The state every peer keeps identical, and the one function that changes
//! it: [`transition`], which applies a turn's entry.
//!
//! The hashed state is the game's own state plus each player's status
//! (playing, skipped, played by a bot, forfeited) and the turn number.

use std::fmt;

use super::codec::Encoder;
use super::crypto::sha256;
use super::dice::Roll;
use super::genesis::{GameSettings, GenesisPlayer, GenesisRecord, TimeoutRule};
use super::message::{Body, Owed, Ruling, SignedMessage, VoteChoice};
use super::proof::verify_static;
use super::rules::GameRules;
use super::{Hash, PlayerId, Turn, PROTOCOL_VERSION};

const STATE_DOMAIN: &[u8] = b"p2p-turn/state/v1";

/// Whether and how a player takes part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlayerStatus {
    Playing,
    /// Its turns pass until it returns.
    Skipped,
    /// A deterministic bot plays its turns until it returns.
    Bot,
    Forfeited,
}

impl PlayerStatus {
    fn tag(self) -> u8 {
        match self {
            Self::Playing => 0,
            Self::Skipped => 1,
            Self::Bot => 2,
            Self::Forfeited => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerSlot {
    pub id: PlayerId,
    pub status: PlayerStatus,
    /// The turn the status last changed.
    pub since: Turn,
}

/// The agreed state after `turn` entries.
#[derive(Clone, Debug)]
pub struct GameState<S> {
    pub turn: Turn,
    /// Sorted by ID.
    pub players: Vec<PlayerSlot>,
    pub game: S,
}

impl<S: Clone> GameState<S> {
    pub fn initial<R: GameRules<State = S>>(rules: &R, genesis: &GenesisRecord) -> Self {
        Self {
            turn: 0,
            players: genesis
                .players
                .iter()
                .map(|p| PlayerSlot {
                    id: p.id,
                    status: PlayerStatus::Playing,
                    since: 0,
                })
                .collect(),
            game: rules.initial_state(&genesis.turn_order),
        }
    }

    pub fn encode<R: GameRules<State = S>>(&self, rules: &R, e: &mut Encoder) {
        e.u64(self.turn);
        e.list(&self.players, |e, p| {
            e.u32(p.id).u8(p.status.tag()).u64(p.since);
        });
        rules.encode_state(&self.game, e);
    }

    /// SHA-256 of the canonical bytes.
    pub fn hash<R: GameRules<State = S>>(&self, rules: &R) -> Hash {
        let mut e = Encoder::new();
        e.fixed(STATE_DOMAIN);
        self.encode(rules, &mut e);
        sha256(&[&e.finish()])
    }

    pub fn slot(&self, id: PlayerId) -> Option<&PlayerSlot> {
        self.players
            .binary_search_by_key(&id, |p| p.id)
            .ok()
            .map(|i| &self.players[i])
    }

    fn slot_mut(&mut self, id: PlayerId) -> Option<&mut PlayerSlot> {
        self.players
            .binary_search_by_key(&id, |p| p.id)
            .ok()
            .map(move |i| &mut self.players[i])
    }

    pub fn status(&self, id: PlayerId) -> Option<PlayerStatus> {
        self.slot(id).map(|s| s.status)
    }

    /// Players who have not forfeited.
    pub fn eligible(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.players
            .iter()
            .filter(|p| p.status != PlayerStatus::Forfeited)
            .map(|p| p.id)
    }

    pub fn eligible_count(&self) -> usize {
        self.eligible().count()
    }

    /// Matching ACKs a turn needs: more than half of the players who have not
    /// forfeited.
    pub fn quorum(&self) -> usize {
        self.eligible_count() / 2 + 1
    }

    pub fn playing(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.players
            .iter()
            .filter(|p| p.status == PlayerStatus::Playing)
            .map(|p| p.id)
    }

    pub fn active<R: GameRules<State = S>>(&self, rules: &R) -> Option<PlayerId> {
        if self.eligible_count() < 2 {
            return None;
        }
        rules.active_player(&self.game)
    }

    pub fn is_over<R: GameRules<State = S>>(&self, rules: &R) -> bool {
        self.active(rules).is_none()
    }

    /// The player who rolls and proposes for a bot: the lowest ID still
    /// playing in person.
    pub fn referee(&self) -> Option<PlayerId> {
        self.playing().next()
    }

    /// Who may start a roll now: the active player, or the referee on a bot's
    /// turn.
    pub fn roller<R: GameRules<State = S>>(&self, rules: &R) -> Option<PlayerId> {
        let a = self.active(rules)?;
        match self.status(a)? {
            PlayerStatus::Playing => Some(a),
            PlayerStatus::Bot => self.referee(),
            _ => None,
        }
    }

    /// Rolls the roller may start this turn.
    pub fn roll_limit<R: GameRules<State = S>>(&self, rules: &R) -> u32 {
        match self.active(rules) {
            Some(a) if self.status(a) == Some(PlayerStatus::Bot) => rules.bot_rolls(&self.game, a),
            Some(_) => rules.max_rolls(&self.game),
            None => 0,
        }
    }

    fn set_status(&mut self, id: PlayerId, status: PlayerStatus, turn: Turn) {
        if let Some(s) = self.slot_mut(id) {
            if s.status != status {
                s.status = status;
                s.since = turn;
            }
        }
    }
}

/// Why an entry cannot be applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    NotAProposal,
    WrongGame,
    WrongTurn {
        expected: Turn,
        got: Turn,
    },
    WrongPrevHash,
    GameOver,
    /// The sender is not the active player.
    OutOfTurn,
    NotPlaying,
    /// The rules refuse the move.
    Illegal(String),
    /// The move lists rolls other than every roll of its turn.
    WrongRolls,
    /// A roll of this turn is missing from the move.
    OmittedRoll(u64),
    /// Some listed roll has not completed yet: wait.
    RollsIncomplete,
    InvalidRuling(&'static str),
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProposal => write!(f, "not a MOVE or ruling"),
            Self::WrongGame => write!(f, "another game's message"),
            Self::WrongTurn { expected, got } => write!(f, "turn {got}, expected {expected}"),
            Self::WrongPrevHash => write!(f, "previous state hash does not match"),
            Self::GameOver => write!(f, "the game is over"),
            Self::OutOfTurn => write!(f, "not that player's turn"),
            Self::NotPlaying => write!(f, "that player is not playing in person"),
            Self::Illegal(r) => write!(f, "illegal move: {r}"),
            Self::WrongRolls => write!(f, "the move does not list this turn's rolls"),
            Self::OmittedRoll(k) => write!(f, "the move leaves out roll {k}"),
            Self::RollsIncomplete => write!(f, "a roll has not completed"),
            Self::InvalidRuling(r) => write!(f, "invalid ruling: {r}"),
        }
    }
}

/// The kind of a log entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Move,
    Timeout,
    Cheat,
    Vote,
    BotTurn,
    Return,
}

impl EntryKind {
    pub fn of(proposal: &SignedMessage) -> Option<Self> {
        Some(match &proposal.body {
            Body::Move(_) => Self::Move,
            Body::Ruling(r) => match r.ruling {
                Ruling::Timeout { .. } => Self::Timeout,
                Ruling::Cheat { .. } => Self::Cheat,
                Ruling::Vote { .. } => Self::Vote,
                Ruling::BotTurn { .. } => Self::BotTurn,
                Ruling::Return { .. } => Self::Return,
            },
            _ => return None,
        })
    }

    /// Whether the entry uses the turn's rolls (a move by a player or a bot).
    pub fn plays(self) -> bool {
        matches!(self, Self::Move | Self::BotTurn)
    }
}

/// Applies one entry: the deterministic heart of the protocol, run by every
/// peer for every turn and again for every replay of the log.
///
/// `rolls` are the outcomes of the proposal's `roll_indexes`, in order.
/// Checks that depend on a peer's clock (timeouts) or on the dice
/// bookkeeping are not made here.
pub fn transition<R: GameRules>(
    rules: &R,
    genesis: &GenesisRecord,
    game_id: &Hash,
    state: &GameState<R::State>,
    state_hash: &Hash,
    proposal: &SignedMessage,
    rolls: &[Roll],
) -> Result<GameState<R::State>, Rejection> {
    let (turn, prev) = match &proposal.body {
        Body::Move(m) => (m.turn, &m.prev_state_hash),
        Body::Ruling(r) => (r.turn, &r.prev_state_hash),
        _ => return Err(Rejection::NotAProposal),
    };
    if proposal.body.game_id() != game_id {
        return Err(Rejection::WrongGame);
    }
    if turn != state.turn + 1 {
        return Err(Rejection::WrongTurn {
            expected: state.turn + 1,
            got: turn,
        });
    }
    if prev != state_hash {
        return Err(Rejection::WrongPrevHash);
    }
    if rolls.len() != proposal.proposal_rolls().len() {
        return Err(Rejection::WrongRolls);
    }
    let active = state.active(rules);
    let from = proposal.from;
    let mut next = state.clone();
    next.turn = turn;

    match &proposal.body {
        Body::Move(m) => {
            let a = active.ok_or(Rejection::GameOver)?;
            if from != a {
                return Err(Rejection::OutOfTurn);
            }
            if state.status(a) != Some(PlayerStatus::Playing) {
                return Err(Rejection::NotPlaying);
            }
            if rolls.len() as u64 > rules.max_rolls(&state.game) as u64 {
                return Err(Rejection::Illegal("more rolls than the rules allow".into()));
            }
            next.game = rules
                .apply(&state.game, a, &m.move_data, rolls)
                .map_err(|e| Rejection::Illegal(e.0))?;
        }
        Body::Ruling(r) => {
            if !matches!(r.ruling, Ruling::BotTurn { .. }) && !rolls.is_empty() {
                return Err(Rejection::WrongRolls);
            }
            apply_ruling(
                rules, genesis, game_id, state, &mut next, from, &r.ruling, rolls,
            )?;
        }
        _ => unreachable!(),
    }

    // Skipped and forfeited players' turns pass on their own.
    for _ in 0..next.players.len() {
        let Some(a) = next.active(rules) else { break };
        match next.status(a) {
            Some(PlayerStatus::Skipped) | Some(PlayerStatus::Forfeited) => {
                next.game = rules.pass_turn(&next.game, a);
            }
            _ => break,
        }
    }
    Ok(next)
}

#[allow(clippy::too_many_arguments)]
fn apply_ruling<R: GameRules>(
    rules: &R,
    genesis: &GenesisRecord,
    game_id: &Hash,
    state: &GameState<R::State>,
    next: &mut GameState<R::State>,
    proposer: PlayerId,
    ruling: &Ruling,
    rolls: &[Roll],
) -> Result<(), Rejection> {
    let turn = next.turn;
    let active = state.active(rules);
    let forfeit = |next: &mut GameState<R::State>, p: PlayerId| {
        next.set_status(p, PlayerStatus::Forfeited, turn);
        next.game = rules.forfeit(&next.game, p);
    };
    let not_forfeited =
        |p: PlayerId| matches!(state.status(p), Some(s) if s != PlayerStatus::Forfeited);

    match ruling {
        Ruling::Timeout { player, owed } => {
            let p = *player;
            if p == proposer {
                return Err(Rejection::InvalidRuling("a player cannot time itself out"));
            }
            if !not_forfeited(p) {
                return Err(Rejection::InvalidRuling("that player already forfeited"));
            }
            let two_players = state.eligible_count() == 2;
            match owed {
                Owed::Move => {
                    if active != Some(p) {
                        return Err(Rejection::InvalidRuling("that player does not owe a move"));
                    }
                    match state.status(p) {
                        Some(PlayerStatus::Bot) => next.game = rules.pass_turn(&state.game, p),
                        _ if two_players => forfeit(next, p),
                        _ => match genesis.timeout_rule {
                            TimeoutRule::Pass => next.game = rules.pass_turn(&state.game, p),
                            TimeoutRule::Skip => {
                                next.set_status(p, PlayerStatus::Skipped, turn);
                                next.game = rules.pass_turn(&state.game, p);
                            }
                            TimeoutRule::Forfeit => forfeit(next, p),
                        },
                    }
                }
                Owed::Ack => {
                    if !two_players {
                        return Err(Rejection::InvalidRuling(
                            "a missing ACK forfeits only between two players",
                        ));
                    }
                    forfeit(next, p);
                }
            }
        }
        Ruling::Cheat { accused, proof } => {
            if !not_forfeited(*accused) {
                return Err(Rejection::InvalidRuling("that player already forfeited"));
            }
            verify_static(genesis, game_id, *accused, proof).map_err(Rejection::InvalidRuling)?;
            forfeit(next, *accused);
        }
        Ruling::Vote {
            absent,
            choice,
            votes,
        } => {
            let target = match choice {
                VoteChoice::KeepWaiting => {
                    return Err(Rejection::InvalidRuling("keeping waiting changes nothing"))
                }
                VoteChoice::SkipTurns => PlayerStatus::Skipped,
                VoteChoice::Bot => PlayerStatus::Bot,
            };
            let slot = state
                .slot(*absent)
                .ok_or(Rejection::InvalidRuling("unknown absent player"))?;
            if slot.status == PlayerStatus::Forfeited || slot.status == target {
                return Err(Rejection::InvalidRuling("the vote changes nothing"));
            }
            let mut voters = Vec::new();
            for v in votes {
                let Body::Vote(b) = &v.body else {
                    return Err(Rejection::InvalidRuling("not a vote"));
                };
                if !v.verify(genesis)
                    || &b.game_id != game_id
                    || b.absent != *absent
                    || b.choice != *choice
                    || b.turn < slot.since
                    || b.turn > state.turn
                    || v.from == *absent
                    || state.status(v.from) != Some(PlayerStatus::Playing)
                    || voters.contains(&v.from)
                {
                    return Err(Rejection::InvalidRuling("a vote is invalid"));
                }
                voters.push(v.from);
            }
            if voters.len() * 2 <= state.eligible_count() {
                return Err(Rejection::InvalidRuling("no majority of all players"));
            }
            next.set_status(*absent, target, turn);
        }
        Ruling::BotTurn { player } => {
            let p = *player;
            if active != Some(p) || state.status(p) != Some(PlayerStatus::Bot) {
                return Err(Rejection::InvalidRuling("not a bot's turn"));
            }
            if state.referee() != Some(proposer) {
                return Err(Rejection::InvalidRuling(
                    "only the referee proposes a bot's turn",
                ));
            }
            if rolls.len() as u64 != rules.bot_rolls(&state.game, p) as u64 {
                return Err(Rejection::WrongRolls);
            }
            let data = rules.bot_move(&state.game, p, rolls);
            next.game = rules
                .apply(&state.game, p, &data, rolls)
                .map_err(|e| Rejection::Illegal(format!("the bot's move: {}", e.0)))?;
        }
        Ruling::Return { player } => {
            if *player != proposer {
                return Err(Rejection::InvalidRuling("only a player itself returns"));
            }
            match state.status(*player) {
                Some(PlayerStatus::Skipped) | Some(PlayerStatus::Bot) => {
                    next.set_status(*player, PlayerStatus::Playing, turn)
                }
                _ => return Err(Rejection::InvalidRuling("that player is not away")),
            }
        }
    }
    Ok(())
}

/// The initial state hash a genesis record must carry for these rules.
pub fn initial_state_hash<R: GameRules>(rules: &R, genesis: &GenesisRecord) -> Hash {
    GameState::initial(rules, genesis).hash(rules)
}

/// Builds the genesis record for a new game: players sorted by ID, the turn
/// order (by ID unless given), the settings and the initial state hash. Every
/// player then signs it with [`GenesisRecord::sign`].
pub fn genesis_record<R: GameRules>(
    rules: &R,
    mut players: Vec<GenesisPlayer>,
    turn_order: Option<Vec<PlayerId>>,
    settings: &GameSettings,
) -> GenesisRecord {
    players.sort_by_key(|p| p.id);
    let turn_order = turn_order.unwrap_or_else(|| players.iter().map(|p| p.id).collect());
    let mut record = GenesisRecord {
        protocol_version: PROTOCOL_VERSION,
        rules_version: rules.rules_version(),
        players,
        turn_order,
        turn_timeout_ms: settings.turn_timeout_ms,
        reveal_timeout_ms: settings.reveal_timeout_ms,
        timeout_rule: settings.timeout_rule,
        chain_length: settings.chain_length,
        initial_state_hash: [0; 32],
    };
    record.initial_state_hash = initial_state_hash(rules, &record);
    record
}

/// Encodes a whole state, for snapshots.
pub fn state_bytes<R: GameRules>(rules: &R, state: &GameState<R::State>) -> Vec<u8> {
    let mut e = Encoder::new();
    state.encode(rules, &mut e);
    e.finish()
}

/// Reads [`state_bytes`].
pub fn state_from_bytes<R: GameRules>(
    rules: &R,
    bytes: &[u8],
) -> super::codec::DecodeResult<GameState<R::State>> {
    use super::codec::{DecodeError, Decoder};
    let mut d = Decoder::new(bytes);
    let turn = d.u64()?;
    let players = d.list(|d| {
        Ok(PlayerSlot {
            id: d.u32()?,
            status: match d.u8()? {
                0 => PlayerStatus::Playing,
                1 => PlayerStatus::Skipped,
                2 => PlayerStatus::Bot,
                3 => PlayerStatus::Forfeited,
                _ => return Err(DecodeError("unknown player status")),
            },
            since: d.u64()?,
        })
    })?;
    let game = rules.decode_state(&mut d)?;
    d.finish()?;
    Ok(GameState {
        turn,
        players,
        game,
    })
}
