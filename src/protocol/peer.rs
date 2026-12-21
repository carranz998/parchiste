//! One player's peer: the protocol as a state machine without I/O.
//!
//! A transport feeds it what happens (connections, received bytes, the time)
//! and sends what it asks for; the game's front end starts rolls, submits
//! moves and votes, and reads the events. Time is a plain millisecond count
//! supplied by the caller, so the peer is deterministic and testable.
//!
//! A turn goes like this:
//!
//! 1. The active player starts any dice rolls it needs (ROLL); every listed
//!    player reveals its next chain link (DICE_REVEAL) and every peer
//!    combines the links into the same result.
//! 2. The active player sends its MOVE, listing every roll of the turn.
//! 3. Each peer checks the MOVE against its own copy of the state. An invalid
//!    move changes nothing and its signed copy is the proof of cheating.
//! 4. A valid move is written to the log on disk, applied, and acknowledged
//!    to every peer with the new state hash (ACK).
//! 5. The turn ends once every connected peer, and more than half of the
//!    players still in the game, acknowledged the same new state hash.
//!    Entries that lead to the same state (several peers proposing the same
//!    forfeit, say) are interchangeable: the state, which every later MOVE
//!    chains to, is what is agreed.
//!
//! When the active player cannot or will not move, a ruling takes the turn's
//! place in the log: a timeout, a proven cheat, a vote on a long absence, a
//! bot's move or a player's return. A ruling is checked and acknowledged like
//! a move; when a move and a ruling compete for a turn, the move wins, and
//! between rulings the lowest hash wins, so every peer settles on the same
//! entry.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::fmt;
use std::io;
use std::sync::Arc;

use super::codec::Canonical;
use super::dice::{HashChain, Roll};
use super::genesis::{GenesisError, PlayerSecrets, SignedGenesis};
use super::ledger::{Ledger, LogError, RevealRejection, RollRejection, Snapshot};
use super::message::{
    Ack, Body, CheatProof, CheatReport, DiceReveal, Heartbeat, Hello, Move, NewAnchor, Owed,
    RollRequest, Ruling, RulingMsg, SignedMessage, Slot, SyncRequest, SyncResponse, Vote,
    VoteChoice,
};
use super::proof::{proof_name, verify_static};
use super::rules::GameRules;
use super::state::{
    initial_state_hash, state_bytes, state_from_bytes, EntryKind, GameState, PlayerStatus,
    Rejection,
};
use super::store::{LogStore, Record, SavedGame};
use super::{Hash, LogEntry, PlayerId, RollIndex, Turn, RENEW_WHEN_LINKS_REMAIN, SNAPSHOT_EVERY};
use crate::protocol::dice::ChainError;

/// Local tuning: how often to show we are alive and when to give up on a
/// silent peer. These are not part of the genesis record.
#[derive(Clone, Debug)]
pub struct PeerConfig {
    pub heartbeat_interval_ms: u64,
    pub disconnect_after_ms: u64,
    /// Messages held for a later turn, at most.
    pub max_buffered: usize,
}

impl Default for PeerConfig {
    fn default() -> Self {
        Self {
            heartbeat_interval_ms: 5_000,
            disconnect_after_ms: 30_000,
            max_buffered: 10_000,
        }
    }
}

/// Something for the transport to do.
#[derive(Clone, Debug)]
pub enum Outgoing {
    /// Send these bytes, one encoded [`SignedMessage`], to a player.
    Send { to: PlayerId, bytes: Arc<Vec<u8>> },
    /// Close the connection to a player that cannot play this game.
    Disconnect(PlayerId),
}

/// How the game ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameEnd {
    /// The rules say the game is over, or fewer than two players remain.
    Finished,
    /// Two players disagree on the state even after replaying the signed
    /// log. Both keep the log so anyone can check it later.
    Dispute { turn: Turn },
}

/// What happened, for the front end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Connected(PlayerId),
    Disconnected(PlayerId),
    RollStarted {
        roll_index: RollIndex,
        roller: PlayerId,
        participants: Vec<PlayerId>,
    },
    RollCompleted(Roll),
    /// This peer applied and acknowledged an entry; the turn ends when
    /// enough peers have too.
    EntryApplied {
        turn: Turn,
        kind: EntryKind,
        proposer: PlayerId,
    },
    TurnCompleted {
        turn: Turn,
        kind: EntryKind,
        proposer: PlayerId,
        state_hash: Hash,
    },
    /// Our move for this turn lost to another entry; submit it again if it
    /// is still our turn.
    MoveDiscarded {
        turn: Turn,
    },
    StatusChanged {
        player: PlayerId,
        status: PlayerStatus,
    },
    CheatDetected {
        accused: PlayerId,
        what: &'static str,
    },
    /// A message was dropped.
    Rejected {
        from: PlayerId,
        what: &'static str,
        reason: String,
    },
    /// A ROLL left out a player this peer sees connected.
    RollLeavesOutConnected {
        roll_index: RollIndex,
        missing: Vec<PlayerId>,
    },
    /// `player` acknowledged a different state hash for `turn`.
    StateMismatch {
        turn: Turn,
        player: PlayerId,
    },
    /// Replaying the log showed this peer's own state was wrong; it now
    /// follows the log.
    SelfRepaired {
        turn: Turn,
    },
    /// Caught up from another peer's log.
    Synced {
        turn: Turn,
    },
    /// `player` has been gone past the turn timeout: the others may vote.
    LongAbsence {
        player: PlayerId,
    },
    IncompatiblePeer {
        player: PlayerId,
        reason: String,
    },
    GameOver(GameEnd),
    Warning(String),
}

/// Why a front-end request was refused.
#[derive(Debug)]
pub enum PeerError {
    Genesis(GenesisError),
    Log(LogError),
    Storage(io::Error),
    NotInGame,
    WrongSecrets,
    GameOver,
    NotYourTurn,
    TurnDecided,
    AlreadyMoved,
    TooManyRolls,
    RollsIncomplete,
    NotEnoughPlayers,
    WaitingForAnchors,
    Rejected(Rejection),
    BadVote,
}

impl fmt::Display for PeerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Genesis(e) => write!(f, "{e}"),
            Self::Log(e) => write!(f, "{e}"),
            Self::Storage(e) => write!(f, "storage: {e}"),
            Self::NotInGame => write!(f, "this player is not in the genesis record"),
            Self::WrongSecrets => write!(f, "the secrets do not match the genesis record"),
            Self::GameOver => write!(f, "the game is over"),
            Self::NotYourTurn => write!(f, "it is not this player's turn"),
            Self::TurnDecided => write!(f, "this turn already has an entry"),
            Self::AlreadyMoved => write!(f, "a move was already sent for this turn"),
            Self::TooManyRolls => write!(f, "no more rolls this turn"),
            Self::RollsIncomplete => write!(f, "a roll has not completed"),
            Self::NotEnoughPlayers => write!(f, "a roll needs two connected players"),
            Self::WaitingForAnchors => write!(f, "waiting for players' new chain anchors"),
            Self::Rejected(r) => write!(f, "{r}"),
            Self::BadVote => write!(f, "cannot vote on that player"),
        }
    }
}

impl std::error::Error for PeerError {}

impl From<io::Error> for PeerError {
    fn from(e: io::Error) -> Self {
        Self::Storage(e)
    }
}

impl From<GenesisError> for PeerError {
    fn from(e: GenesisError) -> Self {
        Self::Genesis(e)
    }
}

impl From<LogError> for PeerError {
    fn from(e: LogError) -> Self {
        Self::Log(e)
    }
}

#[derive(Clone, Debug)]
struct Link {
    connected: bool,
    last_heard: u64,
    last_sent: u64,
    /// When `connected` last changed.
    since: u64,
    last_turn: Turn,
    desynced_since: Option<u64>,
    absence_reported: bool,
}

impl Link {
    fn new(now: u64) -> Self {
        Self {
            connected: false,
            last_heard: now,
            last_sent: now,
            since: now,
            last_turn: 0,
            desynced_since: None,
            absence_reported: false,
        }
    }
}

struct Candidate<S> {
    msg: SignedMessage,
    entry_hash: Hash,
    state: GameState<S>,
    state_hash: Hash,
    /// 0 for a move (by a player or a bot), 1 for other rulings.
    priority: u8,
}

struct Pending<S> {
    turn: Turn,
    started_at: u64,
    candidates: BTreeMap<Hash, Candidate<S>>,
    chosen: Option<Hash>,
    chosen_at: u64,
    acks: BTreeMap<PlayerId, SignedMessage>,
    /// Proposals waiting for dice or for this peer's own timer.
    waiting: Vec<SignedMessage>,
    roll_seen_at: BTreeMap<RollIndex, u64>,
    /// Rulings this peer already proposed for this turn.
    proposed: BTreeSet<Vec<u8>>,
    my_move: Option<Hash>,
}

impl<S> Pending<S> {
    fn new(turn: Turn, now: u64) -> Self {
        Self {
            turn,
            started_at: now,
            candidates: BTreeMap::new(),
            chosen: None,
            chosen_at: now,
            acks: BTreeMap::new(),
            waiting: Vec::new(),
            roll_seen_at: BTreeMap::new(),
            proposed: BTreeSet::new(),
            my_move: None,
        }
    }
}

enum Gate {
    Ripe,
    Hold,
    Invalid(&'static str),
}

/// One player's peer.
pub struct Peer<R: GameRules> {
    rules: R,
    genesis: SignedGenesis,
    game_id: Hash,
    me: PlayerId,
    secrets: PlayerSecrets,
    store: Box<dyn LogStore>,
    config: PeerConfig,
    ledger: Ledger<R>,
    pending: Pending<R::State>,
    links: BTreeMap<PlayerId, Link>,
    seen: HashSet<Hash>,
    slots: BTreeMap<(PlayerId, Slot), SignedMessage>,
    future: VecDeque<(PlayerId, SignedMessage)>,
    votes: BTreeMap<(PlayerId, PlayerId), SignedMessage>,
    wanted: Vec<Ruling>,
    reported: BTreeSet<PlayerId>,
    mismatch_checked: BTreeSet<(PlayerId, Turn)>,
    outbox: Vec<Outgoing>,
    events: Vec<Event>,
    end: Option<GameEnd>,
    now: u64,
    /// Bumped whenever something changes that could unblock buffered work.
    generation: u64,
}

impl<R: GameRules> Peer<R> {
    /// Starts a new game from a genesis record every player signed. Writes
    /// the record and the secrets to `store`.
    pub fn new(
        rules: R,
        genesis: SignedGenesis,
        secrets: PlayerSecrets,
        mut store: Box<dyn LogStore>,
        config: PeerConfig,
        now: u64,
    ) -> Result<Self, PeerError> {
        check_setup(&rules, &genesis, &secrets)?;
        store.save_secrets(&secrets)?;
        store.append(&Record::Genesis(genesis.clone()))?;
        let ledger = Ledger::new(&rules, &genesis.record);
        Ok(Self::assemble(
            rules, genesis, secrets, store, config, ledger, now,
        ))
    }

    /// Restarts from a saved log, checking every signature and hash again.
    /// The peer then reconnects and catches up like any returning peer.
    pub fn resume(
        rules: R,
        saved: SavedGame,
        secrets: PlayerSecrets,
        store: Box<dyn LogStore>,
        config: PeerConfig,
        now: u64,
    ) -> Result<Self, PeerError> {
        check_setup(&rules, &saved.genesis, &secrets)?;
        let snapshot = saved.snapshots.last().and_then(|(turn, bytes, carried)| {
            state_from_bytes(&rules, bytes).ok().map(|state| {
                (
                    *turn,
                    Snapshot {
                        state,
                        carried: carried.clone(),
                    },
                )
            })
        });
        let ledger = Ledger::from_log(
            &rules,
            &saved.genesis.record,
            &saved.entries,
            snapshot,
            true,
        )?;
        let genesis = saved.genesis;
        Ok(Self::assemble(
            rules, genesis, secrets, store, config, ledger, now,
        ))
    }

    fn assemble(
        rules: R,
        genesis: SignedGenesis,
        secrets: PlayerSecrets,
        store: Box<dyn LogStore>,
        config: PeerConfig,
        ledger: Ledger<R>,
        now: u64,
    ) -> Self {
        let me = secrets.player;
        let links = genesis
            .record
            .player_ids()
            .filter(|p| *p != me)
            .map(|p| (p, Link::new(now)))
            .collect();
        let pending = Pending::new(ledger.pending_turn(), now);
        let end = ledger.state().is_over(&rules).then_some(GameEnd::Finished);
        Self {
            game_id: genesis.game_id(),
            rules,
            genesis,
            me,
            secrets,
            store,
            config,
            ledger,
            pending,
            links,
            seen: HashSet::new(),
            slots: BTreeMap::new(),
            future: VecDeque::new(),
            votes: BTreeMap::new(),
            wanted: Vec::new(),
            reported: BTreeSet::new(),
            mismatch_checked: BTreeSet::new(),
            outbox: Vec::new(),
            events: Vec::new(),
            end,
            now,
            generation: 0,
        }
    }

    // --- Queries -------------------------------------------------------------

    pub fn me(&self) -> PlayerId {
        self.me
    }

    pub fn game_id(&self) -> Hash {
        self.game_id
    }

    pub fn genesis(&self) -> &SignedGenesis {
        &self.genesis
    }

    pub fn rules(&self) -> &R {
        &self.rules
    }

    /// The agreed state, after the last completed turn.
    pub fn state(&self) -> &GameState<R::State> {
        self.ledger.state()
    }

    pub fn state_hash(&self) -> Hash {
        self.ledger.state_hash()
    }

    /// Turns completed.
    pub fn turn(&self) -> Turn {
        self.ledger.turn()
    }

    pub fn active_player(&self) -> Option<PlayerId> {
        self.state().active(&self.rules)
    }

    pub fn is_my_turn(&self) -> bool {
        self.end.is_none()
            && self.active_player() == Some(self.me)
            && self.state().status(self.me) == Some(PlayerStatus::Playing)
    }

    pub fn status(&self, player: PlayerId) -> Option<PlayerStatus> {
        self.state().status(player)
    }

    /// The completed rolls of the turn being played, in order.
    pub fn current_rolls(&self) -> Vec<Roll> {
        self.ledger
            .pending_roll_indexes()
            .into_iter()
            .filter_map(|k| self.ledger.outcomes(&[k]).ok())
            .flatten()
            .collect()
    }

    /// Whether a roll of this turn is still waiting for reveals.
    pub fn roll_in_progress(&self) -> bool {
        self.ledger
            .pending_roll_indexes()
            .iter()
            .any(|k| self.ledger.roll(*k).is_some_and(|r| !r.is_complete()))
    }

    /// Whether this peer applied an entry for the turn being played and is
    /// waiting for the others' ACKs.
    pub fn awaiting_acks(&self) -> bool {
        self.pending.chosen.is_some()
    }

    pub fn log(&self) -> &[LogEntry] {
        self.ledger.entries()
    }

    pub fn game_end(&self) -> Option<&GameEnd> {
        self.end.as_ref()
    }

    pub fn is_connected(&self, player: PlayerId) -> bool {
        self.links.get(&player).is_some_and(|l| l.connected)
    }

    pub fn connected_players(&self) -> Vec<PlayerId> {
        self.links
            .iter()
            .filter(|(_, l)| l.connected)
            .map(|(p, _)| *p)
            .collect()
    }

    /// What the transport must do, oldest first.
    pub fn take_outgoing(&mut self) -> Vec<Outgoing> {
        std::mem::take(&mut self.outbox)
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The player that sent these bytes, if they are a validly signed HELLO
    /// for this game: how a transport learns who is on an accepted
    /// connection.
    pub fn identify(&self, bytes: &[u8]) -> Option<PlayerId> {
        let msg = SignedMessage::from_bytes(bytes).ok()?;
        let ok = matches!(msg.body, Body::Hello(_))
            && msg.body.game_id() == &self.game_id
            && msg.from != self.me
            && msg.verify(&self.genesis.record);
        ok.then_some(msg.from)
    }

    // --- Transport input -----------------------------------------------------

    /// A connection to `player` is up: greet it.
    pub fn on_connected(&mut self, player: PlayerId, now: u64) {
        self.now = now;
        let Some(link) = self.links.get_mut(&player) else {
            return;
        };
        let was = link.connected;
        link.connected = true;
        link.last_heard = now;
        link.since = now;
        link.absence_reported = false;
        if !was {
            self.events.push(Event::Connected(player));
        }
        let hello = self.sign(Body::Hello(Hello {
            game_id: self.game_id,
            rules_version: self.rules.rules_version(),
            last_turn: self.ledger.turn(),
            state_hash: self.ledger.state_hash(),
        }));
        self.send(player, &hello);
        self.settle();
    }

    /// The connection to `player` is gone.
    pub fn on_disconnected(&mut self, player: PlayerId, now: u64) {
        self.now = now;
        self.mark_disconnected(player);
        self.settle();
    }

    /// Bytes received from `conn`: one encoded [`SignedMessage`].
    pub fn on_bytes(&mut self, conn: PlayerId, bytes: &[u8], now: u64) {
        self.now = now;
        match SignedMessage::from_bytes(bytes) {
            Ok(msg) => self.receive(conn, msg),
            Err(e) => self.events.push(Event::Rejected {
                from: conn,
                what: "message",
                reason: e.to_string(),
            }),
        }
        self.settle();
    }

    pub fn on_message(&mut self, conn: PlayerId, msg: SignedMessage, now: u64) {
        self.now = now;
        self.receive(conn, msg);
        self.settle();
    }

    /// Lets time pass: heartbeats, disconnects and timeouts.
    pub fn tick(&mut self, now: u64) {
        self.now = now;
        let silent: Vec<PlayerId> = self
            .links
            .iter()
            .filter(|(_, l)| {
                l.connected && now.saturating_sub(l.last_heard) >= self.config.disconnect_after_ms
            })
            .map(|(p, _)| *p)
            .collect();
        for p in silent {
            self.mark_disconnected(p);
        }
        let idle: Vec<PlayerId> = self
            .links
            .iter()
            .filter(|(_, l)| {
                l.connected && now.saturating_sub(l.last_sent) >= self.config.heartbeat_interval_ms
            })
            .map(|(p, _)| *p)
            .collect();
        if !idle.is_empty() {
            let hb = self.sign(Body::Heartbeat(Heartbeat {
                game_id: self.game_id,
                last_turn: self.ledger.turn(),
            }));
            for p in idle {
                self.send(p, &hb);
            }
        }
        self.settle();
    }

    // --- Front-end requests ----------------------------------------------------

    /// Starts a dice roll with every connected player. Returns its index.
    pub fn start_roll(&mut self, now: u64) -> Result<RollIndex, PeerError> {
        self.now = now;
        self.check_playable()?;
        if self.state().roller(&self.rules) != Some(self.me) {
            return Err(PeerError::NotYourTurn);
        }
        let k = self.begin_roll()?;
        self.settle();
        Ok(k)
    }

    /// Sends this turn's move, using every roll made this turn. A move the
    /// rules refuse is not sent.
    pub fn submit_move(&mut self, move_data: Vec<u8>, now: u64) -> Result<(), PeerError> {
        self.now = now;
        self.check_playable()?;
        if !self.is_my_turn() {
            return Err(PeerError::NotYourTurn);
        }
        let turn = self.ledger.pending_turn();
        if self.slots.contains_key(&(self.me, Slot::Move(turn))) {
            return Err(PeerError::AlreadyMoved);
        }
        let msg = self.sign(Body::Move(Move {
            game_id: self.game_id,
            turn,
            prev_state_hash: self.ledger.state_hash(),
            move_data,
            roll_indexes: self.ledger.pending_roll_indexes(),
        }));
        match self.ledger.evaluate(&self.rules, &msg) {
            Ok(_) => {}
            Err(Rejection::RollsIncomplete) => return Err(PeerError::RollsIncomplete),
            Err(e) => return Err(PeerError::Rejected(e)),
        }
        self.pending.my_move = Some(msg.hash());
        self.publish_signed(msg);
        self.settle();
        Ok(())
    }

    /// Votes on what to do about a long-absent player.
    pub fn vote(
        &mut self,
        absent: PlayerId,
        choice: VoteChoice,
        now: u64,
    ) -> Result<(), PeerError> {
        self.now = now;
        self.check_playable()?;
        let absent_ok = absent != self.me
            && matches!(self.status(absent), Some(s) if s != PlayerStatus::Forfeited);
        if !absent_ok || self.status(self.me) != Some(PlayerStatus::Playing) {
            return Err(PeerError::BadVote);
        }
        self.publish(Body::Vote(Vote {
            game_id: self.game_id,
            turn: self.ledger.turn(),
            absent,
            choice,
        }));
        self.settle();
        Ok(())
    }

    fn check_playable(&self) -> Result<(), PeerError> {
        if self.end.is_some() || self.state().is_over(&self.rules) {
            return Err(PeerError::GameOver);
        }
        if self.pending.chosen.is_some() {
            return Err(PeerError::TurnDecided);
        }
        Ok(())
    }

    fn begin_roll(&mut self) -> Result<RollIndex, PeerError> {
        let indexes = self.ledger.pending_roll_indexes();
        if indexes.len() as u64 >= self.state().roll_limit(&self.rules) as u64 {
            return Err(PeerError::TooManyRolls);
        }
        if indexes
            .iter()
            .any(|k| !self.ledger.roll(*k).is_some_and(|r| r.is_complete()))
        {
            return Err(PeerError::RollsIncomplete);
        }
        let k = self.ledger.next_roll_index();
        let participants: Vec<PlayerId> = self
            .state()
            .playing()
            .filter(|p| *p == self.me || self.is_connected(*p))
            .collect();
        if participants.len() < 2 {
            return Err(PeerError::NotEnoughPlayers);
        }
        if participants
            .iter()
            .any(|p| !self.ledger.chains().covers(*p, k))
        {
            return Err(PeerError::WaitingForAnchors);
        }
        self.publish(Body::Roll(RollRequest {
            game_id: self.game_id,
            turn: self.ledger.pending_turn(),
            roll_index: k,
            participants,
        }));
        Ok(k)
    }

    // --- Sending ---------------------------------------------------------------

    fn sign(&self, body: Body) -> SignedMessage {
        SignedMessage::sign(self.me, &self.secrets.key, body)
    }

    fn send(&mut self, to: PlayerId, msg: &SignedMessage) {
        self.send_bytes(to, Arc::new(msg.to_bytes()));
    }

    fn send_bytes(&mut self, to: PlayerId, bytes: Arc<Vec<u8>>) {
        if let Some(l) = self.links.get_mut(&to) {
            l.last_sent = self.now;
        }
        self.outbox.push(Outgoing::Send { to, bytes });
    }

    /// Sends to every connected peer except those listed.
    fn broadcast_except(&mut self, msg: &SignedMessage, except: &[PlayerId]) {
        let bytes = Arc::new(msg.to_bytes());
        let targets: Vec<PlayerId> = self
            .links
            .iter()
            .filter(|(p, l)| l.connected && !except.contains(p))
            .map(|(p, _)| *p)
            .collect();
        for p in targets {
            self.send_bytes(p, bytes.clone());
        }
    }

    fn publish(&mut self, body: Body) -> SignedMessage {
        let msg = self.sign(body);
        self.publish_signed(msg.clone());
        msg
    }

    /// Sends one of our own messages to everyone and handles it here too.
    fn publish_signed(&mut self, msg: SignedMessage) {
        self.seen.insert(msg.hash());
        self.broadcast_except(&msg, &[]);
        let me = self.me;
        self.dispatch(me, msg);
    }

    // --- Receiving ---------------------------------------------------------------

    fn receive(&mut self, conn: PlayerId, msg: SignedMessage) {
        if let Some(l) = self.links.get_mut(&conn) {
            l.last_heard = self.now;
            if !l.connected {
                l.connected = true;
                l.since = self.now;
                l.absence_reported = false;
                self.events.push(Event::Connected(conn));
            }
        }
        if msg.body.game_id() != &self.game_id {
            if matches!(msg.body, Body::Hello(_)) {
                self.events.push(Event::IncompatiblePeer {
                    player: conn,
                    reason: "a different game".into(),
                });
                self.outbox.push(Outgoing::Disconnect(conn));
            }
            return;
        }
        // The hash covers the signature: a message seen before is the same
        // bytes, already verified.
        let hash = msg.hash();
        if self.seen.contains(&hash) {
            return;
        }
        if !msg.verify(&self.genesis.record) {
            self.reject(conn, msg.body.name(), "bad signature");
            return;
        }
        self.seen.insert(hash);
        if self.should_relay(&msg) {
            let except = [conn, msg.from];
            self.broadcast_except(&msg, &except);
        }
        self.dispatch(conn, msg);
    }

    /// Moves, rolls, reveals, anchors, votes and reports are passed on to
    /// every other peer, so a sender cannot tell different peers different
    /// things without everyone seeing both versions.
    fn should_relay(&self, msg: &SignedMessage) -> bool {
        match &msg.body {
            Body::Move(_) | Body::Ruling(_) => {
                msg.proposal_turn().unwrap_or(0) >= self.ledger.pending_turn()
            }
            Body::Roll(r) => r.turn >= self.ledger.pending_turn(),
            Body::DiceReveal(_) | Body::NewAnchor(_) | Body::Vote(_) | Body::CheatReport(_) => true,
            _ => false,
        }
    }

    fn dispatch(&mut self, conn: PlayerId, msg: SignedMessage) {
        let direct = msg.from == conn;
        match &msg.body {
            Body::Hello(h) if direct => {
                let h = h.clone();
                self.on_hello(msg.from, h);
            }
            Body::Heartbeat(hb) if direct => {
                if let Some(l) = self.links.get_mut(&msg.from) {
                    l.last_turn = hb.last_turn;
                }
            }
            Body::SyncRequest(r) if direct => {
                let first = r.first_turn;
                self.send_sync(msg.from, first);
            }
            Body::SyncResponse(_) if direct => {
                let Body::SyncResponse(r) = msg.body else {
                    unreachable!()
                };
                self.on_sync_response(conn, r);
            }
            Body::Ack(_) => self.on_ack(msg),
            Body::Roll(_) => self.on_roll(conn, msg),
            Body::DiceReveal(_) => self.on_reveal(conn, msg),
            Body::NewAnchor(_) => self.on_anchor(conn, msg),
            Body::Move(_) | Body::Ruling(_) => self.on_proposal(conn, msg),
            Body::CheatReport(_) => {
                let Body::CheatReport(r) = msg.body else {
                    unreachable!()
                };
                self.on_cheat_report(r);
            }
            Body::Vote(_) => self.on_vote(msg),
            _ => {}
        }
    }

    fn reject(&mut self, from: PlayerId, what: &'static str, reason: impl fmt::Display) {
        self.events.push(Event::Rejected {
            from,
            what,
            reason: reason.to_string(),
        });
    }

    fn buffer(&mut self, conn: PlayerId, msg: SignedMessage) {
        if self.future.len() >= self.config.max_buffered {
            self.future.pop_front();
        }
        self.future.push_back((conn, msg));
    }

    fn mark_disconnected(&mut self, player: PlayerId) {
        if let Some(l) = self.links.get_mut(&player) {
            if l.connected {
                l.connected = false;
                l.since = self.now;
                self.events.push(Event::Disconnected(player));
            }
        }
    }

    /// Records the message in its slot; a second, different message from the
    /// same sender for the same slot is reported. Returns false then.
    fn check_slot(&mut self, msg: &SignedMessage) -> bool {
        let Some(slot) = msg.slot() else { return true };
        match self.slots.get(&(msg.from, slot)) {
            Some(prev) if prev != msg => {
                let proof = CheatProof::Equivocation {
                    a: Box::new(prev.clone()),
                    b: Box::new(msg.clone()),
                };
                if let Slot::Move(t) = slot {
                    if t == self.pending.turn {
                        let from = msg.from;
                        self.pending.candidates.retain(|_, c| {
                            !(c.msg.from == from && matches!(c.msg.body, Body::Move(_)))
                        });
                        self.generation += 1;
                    }
                }
                self.report(msg.from, proof);
                false
            }
            Some(_) => true,
            None => {
                self.slots.insert((msg.from, slot), msg.clone());
                true
            }
        }
    }

    /// Broadcasts a cheat report and asks for the forfeit ruling.
    fn report(&mut self, accused: PlayerId, proof: CheatProof) {
        if self.status(accused) == Some(PlayerStatus::Forfeited) || !self.reported.insert(accused) {
            return;
        }
        self.events.push(Event::CheatDetected {
            accused,
            what: proof_name(&proof),
        });
        let msg = self.sign(Body::CheatReport(CheatReport {
            game_id: self.game_id,
            accused,
            proof: proof.clone(),
        }));
        self.seen.insert(msg.hash());
        self.broadcast_except(&msg, &[]);
        self.want(Ruling::Cheat { accused, proof });
    }

    fn want(&mut self, ruling: Ruling) {
        if !self.wanted.contains(&ruling) {
            self.wanted.push(ruling);
        }
    }

    // --- Handlers ----------------------------------------------------------------

    fn on_hello(&mut self, from: PlayerId, h: Hello) {
        if h.rules_version != self.rules.rules_version() {
            self.events.push(Event::IncompatiblePeer {
                player: from,
                reason: format!(
                    "rules version {} instead of {}",
                    h.rules_version,
                    self.rules.rules_version()
                ),
            });
            self.outbox.push(Outgoing::Disconnect(from));
            self.mark_disconnected(from);
            return;
        }
        if let Some(l) = self.links.get_mut(&from) {
            l.last_turn = h.last_turn;
        }
        let mine = self.ledger.turn();
        let same_history = self.ledger.hash_at(h.last_turn) == Some(h.state_hash);
        let behind = h.last_turn < mine;
        let has_pending = !self.pending.candidates.is_empty()
            || !self.ledger.pending_messages().is_empty()
            || !self.votes.is_empty();
        if h.last_turn <= mine && (behind || !same_history || has_pending) {
            let first = if same_history { h.last_turn + 1 } else { 1 };
            self.send_sync(from, first);
        }
    }

    fn pending_for_sync(&self) -> Vec<SignedMessage> {
        let mut out = self.ledger.pending_messages();
        out.extend(self.pending.candidates.values().map(|c| c.msg.clone()));
        out.extend(self.pending.waiting.iter().cloned());
        out.extend(self.pending.acks.values().cloned());
        out.extend(self.votes.values().cloned());
        out
    }

    fn send_sync(&mut self, to: PlayerId, first: Turn) {
        let msg = self.sign(Body::SyncResponse(SyncResponse {
            game_id: self.game_id,
            entries: self.ledger.entries_from(first),
            pending: self.pending_for_sync(),
        }));
        self.send(to, &msg);
    }

    fn on_sync_response(&mut self, from: PlayerId, r: SyncResponse) {
        let mut applied = false;
        if let Some(first) = r.entries.first().map(|e| e.turn) {
            let mine = self.ledger.turn();
            let diverged = r
                .entries
                .iter()
                .any(|e| e.turn <= mine && self.ledger.hash_at(e.turn) != Some(e.state_hash))
                || r.entries.iter().any(|e| {
                    e.turn == mine + 1
                        && e.proposal.proposal_prev_hash() != Some(&self.ledger.state_hash())
                });
            if diverged {
                if first == 1 {
                    applied = self.rebuild_from(&r.entries);
                } else {
                    let req = self.sign(Body::SyncRequest(SyncRequest {
                        game_id: self.game_id,
                        first_turn: 1,
                    }));
                    self.send(from, &req);
                }
            } else if first > mine + 1 {
                let req = self.sign(Body::SyncRequest(SyncRequest {
                    game_id: self.game_id,
                    first_turn: mine + 1,
                }));
                self.send(from, &req);
            } else {
                let new: Vec<&LogEntry> = r.entries.iter().filter(|e| e.turn > mine).collect();
                for (i, e) in new.iter().enumerate() {
                    match self.apply_synced(e, new.get(i + 1).copied()) {
                        Ok(()) => applied = true,
                        Err(err) => {
                            self.reject(from, "SYNC_RESPONSE", err);
                            break;
                        }
                    }
                }
            }
        }
        for m in r.pending {
            self.receive(from, m);
        }
        if applied {
            self.events.push(Event::Synced {
                turn: self.ledger.turn(),
            });
            if let Some(e) = self.ledger.entries().last() {
                let ack = Ack {
                    game_id: self.game_id,
                    turn: e.turn,
                    entry_hash: e.entry_hash(),
                    state_hash: e.state_hash,
                };
                let msg = self.sign(Body::Ack(ack));
                self.seen.insert(msg.hash());
                self.broadcast_except(&msg, &[]);
            }
        }
    }

    /// Applies one entry from another peer's log, after checking it in full.
    fn apply_synced(&mut self, e: &LogEntry, next: Option<&LogEntry>) -> Result<(), LogError> {
        let before = self.state().players.clone();
        let ackers = self.ledger.replay(&self.rules, e)?;
        if ackers.len() < self.state().quorum() {
            let excused = next.is_some_and(|n| {
                matches!(&n.proposal.body, Body::Ruling(r)
                    if matches!(r.ruling, Ruling::Timeout { player, owed: Owed::Ack } if !ackers.contains(&player)))
            });
            if !excused {
                // Undo by rebuilding from our own log without the entry.
                let entries = self.ledger.entries()[..self.ledger.entries().len() - 1].to_vec();
                if let Ok(l) =
                    Ledger::from_log(&self.rules, &self.genesis.record, &entries, None, true)
                {
                    self.ledger = l;
                }
                return Err(LogError::NoQuorum(e.turn));
            }
        }
        self.persist_entry(e.clone());
        self.after_commit(e.clone(), before);
        Ok(())
    }

    /// Replaces this peer's log with another, checked from the genesis
    /// record. Returns whether it was taken.
    fn rebuild_from(&mut self, entries: &[LogEntry]) -> bool {
        match Ledger::from_log(&self.rules, &self.genesis.record, entries, None, false) {
            Ok(ledger) => {
                let carry_over = self.ledger.pending_messages();
                self.ledger = ledger;
                for e in self.ledger.entries().to_vec() {
                    self.persist_entry(e);
                }
                self.reset_pending();
                self.end = self
                    .state()
                    .is_over(&self.rules)
                    .then_some(GameEnd::Finished);
                let me = self.me;
                for m in carry_over {
                    self.dispatch(me, m);
                }
                self.generation += 1;
                true
            }
            Err(e) => {
                self.events
                    .push(Event::Warning(format!("refused a log from genesis: {e}")));
                false
            }
        }
    }

    fn on_ack(&mut self, msg: SignedMessage) {
        let Some(a) = msg.as_ack().cloned() else {
            return;
        };
        let pt = self.ledger.pending_turn();
        let from = msg.from;
        if a.turn > pt {
            self.buffer(from, msg);
            return;
        }
        if a.turn == pt {
            self.pending.acks.insert(from, msg);
            self.generation += 1;
            if let Some(c) = self
                .pending
                .chosen
                .and_then(|h| self.pending.candidates.get(&h))
            {
                if a.entry_hash == c.entry_hash {
                    if a.state_hash != c.state_hash {
                        self.on_mismatch(from, a.turn);
                    } else if let Some(l) = self.links.get_mut(&from) {
                        l.desynced_since = None;
                    }
                }
            }
            return;
        }
        let Some(e) = self.ledger.entry(a.turn) else {
            return;
        };
        if a.entry_hash == e.entry_hash() {
            if a.state_hash != e.state_hash {
                self.on_mismatch(from, a.turn);
            } else if let Some(l) = self.links.get_mut(&from) {
                l.desynced_since = None;
            }
        }
    }

    /// Another peer reached a different state from the same entry. The log
    /// decides: replay it, and repair this peer if it was the one wrong.
    fn on_mismatch(&mut self, player: PlayerId, turn: Turn) {
        if !self.mismatch_checked.insert((player, turn)) {
            return;
        }
        if let Ok(replayed) = Ledger::from_log(
            &self.rules,
            &self.genesis.record,
            self.ledger.entries(),
            None,
            true,
        ) {
            if replayed.state_hash() != self.ledger.state_hash() {
                let carry_over = self.ledger.pending_messages();
                self.ledger = replayed;
                self.reset_pending();
                let me = self.me;
                for m in carry_over {
                    self.dispatch(me, m);
                }
                self.events.push(Event::SelfRepaired {
                    turn: self.ledger.turn(),
                });
                self.generation += 1;
                return;
            }
        }
        let now = self.now;
        if let Some(l) = self.links.get_mut(&player) {
            l.desynced_since.get_or_insert(now);
        }
        self.events.push(Event::StateMismatch { turn, player });
        if self.state().eligible_count() == 2 && self.end.is_none() {
            let end = GameEnd::Dispute { turn };
            self.end = Some(end.clone());
            self.events.push(Event::GameOver(end));
        }
    }

    fn on_roll(&mut self, conn: PlayerId, msg: SignedMessage) {
        let Some(r) = msg.as_roll().cloned() else {
            return;
        };
        let pt = self.ledger.pending_turn();
        if r.turn > pt {
            self.buffer(conn, msg);
            return;
        }
        if r.turn < pt && self.ledger.roll(r.roll_index).is_none() {
            return;
        }
        if !self.check_slot(&msg) {
            return;
        }
        match self.ledger.accept_roll(&self.rules, &msg) {
            Ok(true) => {
                self.generation += 1;
                self.pending.roll_seen_at.insert(r.roll_index, self.now);
                self.events.push(Event::RollStarted {
                    roll_index: r.roll_index,
                    roller: msg.from,
                    participants: r.participants.clone(),
                });
                let missing: Vec<PlayerId> = self
                    .state()
                    .playing()
                    .filter(|p| self.is_connected(*p) && !r.participants.contains(p))
                    .collect();
                if !missing.is_empty() {
                    self.events.push(Event::RollLeavesOutConnected {
                        roll_index: r.roll_index,
                        missing,
                    });
                }
                if r.participants.contains(&self.me) {
                    self.reveal(r.turn, r.roll_index);
                }
            }
            Ok(false) => {}
            Err(RollRejection::Malformed) => self.report(
                msg.from,
                CheatProof::BadRoll {
                    roll: Box::new(msg),
                },
            ),
            Err(RollRejection::Future) => self.buffer(conn, msg),
            Err(e) => self.reject(msg.from, "ROLL", format!("{e:?}")),
        }
    }

    fn reveal(&mut self, turn: Turn, k: RollIndex) {
        let Some(link) = self.secrets.chain_for(k).and_then(|c| c.link_for(k)) else {
            self.events
                .push(Event::Warning(format!("no dice chain covers roll {k}")));
            return;
        };
        self.publish(Body::DiceReveal(DiceReveal {
            game_id: self.game_id,
            turn,
            roll_index: k,
            link,
        }));
    }

    fn on_reveal(&mut self, conn: PlayerId, msg: SignedMessage) {
        let Some(rv) = msg.as_reveal().cloned() else {
            return;
        };
        if self.ledger.roll(rv.roll_index).is_none() {
            if rv.roll_index >= self.ledger.next_roll_index() {
                self.buffer(conn, msg);
            }
            return;
        }
        if !self.check_slot(&msg) {
            return;
        }
        match self.ledger.accept_reveal(&msg) {
            Ok(Some(roll)) => {
                self.generation += 1;
                self.events.push(Event::RollCompleted(roll));
            }
            Ok(None) => self.generation += 1,
            Err(RevealRejection::Chain(ChainError::BadLink)) => {
                let length = self.genesis.record.chain_length;
                let base = (rv.roll_index - 1) / length * length;
                let anchor = (base > 0)
                    .then(|| self.ledger.anchor_msg(msg.from, base + 1).cloned())
                    .flatten()
                    .map(Box::new);
                let from = msg.from;
                self.report(
                    from,
                    CheatProof::BadLink {
                        reveal: Box::new(msg),
                        anchor,
                    },
                );
            }
            Err(RevealRejection::Chain(ChainError::NoChain)) => self.buffer(conn, msg),
            Err(e) => self.reject(msg.from, "DICE_REVEAL", format!("{e:?}")),
        }
    }

    fn on_anchor(&mut self, conn: PlayerId, msg: SignedMessage) {
        if !self.check_slot(&msg) {
            return;
        }
        match self.ledger.accept_anchor(&msg) {
            Ok(added) => {
                if added {
                    self.generation += 1;
                }
            }
            Err(ChainError::AnchorOutOfOrder) => self.buffer(conn, msg),
            Err(e) => self.reject(msg.from, "NEW_ANCHOR", e),
        }
    }

    fn on_proposal(&mut self, conn: PlayerId, msg: SignedMessage) {
        let t = msg.proposal_turn().expect("a proposal");
        let pt = self.ledger.pending_turn();
        if matches!(msg.body, Body::Move(_)) {
            if !self.check_slot(&msg) {
                return;
            }
            if let Some(e) = self.ledger.entry(t) {
                let logged = &e.proposal;
                if logged.from == msg.from && matches!(logged.body, Body::Move(_)) && *logged != msg
                {
                    let proof = CheatProof::Equivocation {
                        a: Box::new(logged.clone()),
                        b: Box::new(msg.clone()),
                    };
                    self.report(msg.from, proof);
                }
            }
        }
        if t > pt {
            self.buffer(conn, msg);
            return;
        }
        if t < pt {
            return;
        }
        if let Body::Ruling(r) = &msg.body {
            if let Ruling::Cheat { proof, .. } = &r.ruling {
                let proof = proof.clone();
                self.learn_evidence(&proof);
            }
        }
        self.consider(msg);
    }

    /// Checks a proposal for the turn being played and keeps it as a
    /// candidate, holds it, or rejects it.
    fn consider(&mut self, msg: SignedMessage) {
        if msg.proposal_turn() != Some(self.ledger.pending_turn()) {
            return;
        }
        let h = msg.hash();
        if self.pending.candidates.contains_key(&h) {
            return;
        }
        if let Body::Ruling(r) = &msg.body {
            match self.ruling_gate(&r.ruling) {
                Gate::Ripe => {}
                Gate::Hold => {
                    self.pending.waiting.push(msg);
                    return;
                }
                Gate::Invalid(why) => {
                    self.reject(msg.from, "RULING", why);
                    return;
                }
            }
        }
        match self.ledger.evaluate(&self.rules, &msg) {
            Ok((state, state_hash)) => {
                let priority = match EntryKind::of(&msg) {
                    Some(k) if k.plays() => 0,
                    _ => 1,
                };
                self.pending.candidates.insert(
                    h,
                    Candidate {
                        msg,
                        entry_hash: h,
                        state,
                        state_hash,
                        priority,
                    },
                );
                self.generation += 1;
            }
            Err(Rejection::RollsIncomplete) => self.pending.waiting.push(msg),
            Err(e) if matches!(msg.body, Body::Move(_)) => {
                let from = msg.from;
                match e {
                    Rejection::OutOfTurn => {
                        self.report(from, CheatProof::OutOfTurn { mv: Box::new(msg) })
                    }
                    Rejection::Illegal(_) => {
                        let rolls = self.ledger.roll_evidence(msg.proposal_rolls());
                        self.report(
                            from,
                            CheatProof::IllegalMove {
                                mv: Box::new(msg),
                                rolls,
                            },
                        )
                    }
                    Rejection::OmittedRoll(k) => {
                        let roll = self.ledger.roll(k).map(|r| r.msg.clone());
                        match roll {
                            Some(roll)
                                if roll.from == from
                                    && roll.as_roll().map(|r| r.turn) == msg.proposal_turn() =>
                            {
                                self.report(
                                    from,
                                    CheatProof::OmittedRoll {
                                        mv: Box::new(msg),
                                        roll: Box::new(roll),
                                    },
                                )
                            }
                            _ => self.reject(from, "MOVE", e),
                        }
                    }
                    _ => self.reject(from, "MOVE", e),
                }
            }
            Err(e) => self.reject(msg.from, "RULING", e),
        }
    }

    /// Feeds the messages a proof carries through the normal path, so a peer
    /// that missed them learns them.
    fn learn_evidence(&mut self, proof: &CheatProof) {
        if let CheatProof::WithheldReveal { roll } = proof {
            let me = self.me;
            let m = (**roll).clone();
            if msg_is_new(&self.seen, &m) {
                self.receive(me, m);
            }
        }
    }

    fn on_cheat_report(&mut self, r: CheatReport) {
        if self.status(r.accused) == Some(PlayerStatus::Forfeited) {
            return;
        }
        self.learn_evidence(&r.proof);
        match self.proof_gate(r.accused, &r.proof) {
            Gate::Invalid(why) => self.reject(r.accused, "CHEAT_REPORT", why),
            gate => {
                if matches!(gate, Gate::Ripe) && !self.reported.contains(&r.accused) {
                    self.events.push(Event::CheatDetected {
                        accused: r.accused,
                        what: proof_name(&r.proof),
                    });
                }
                self.want(Ruling::Cheat {
                    accused: r.accused,
                    proof: r.proof,
                });
            }
        }
    }

    fn on_vote(&mut self, msg: SignedMessage) {
        let Some(v) = msg.as_vote().cloned() else {
            return;
        };
        if v.absent == msg.from {
            return;
        }
        let key = (v.absent, msg.from);
        let newer = self
            .votes
            .get(&key)
            .is_none_or(|old| old.as_vote().is_some_and(|o| o.turn <= v.turn));
        if newer {
            self.votes.insert(key, msg);
            self.tally(v.absent);
        }
    }

    fn tally(&mut self, absent: PlayerId) {
        let s = self.state();
        let Some(slot) = s.slot(absent).cloned() else {
            return;
        };
        if slot.status == PlayerStatus::Forfeited {
            return;
        }
        let eligible = s.eligible_count();
        let turn = s.turn;
        let mut decided = Vec::new();
        for choice in [VoteChoice::SkipTurns, VoteChoice::Bot] {
            let target = if choice == VoteChoice::Bot {
                PlayerStatus::Bot
            } else {
                PlayerStatus::Skipped
            };
            if slot.status == target {
                continue;
            }
            let votes: Vec<SignedMessage> = self
                .votes
                .range((absent, 0)..=(absent, PlayerId::MAX))
                .map(|(_, m)| m.clone())
                .filter(|m| {
                    m.as_vote().is_some_and(|v| {
                        v.choice == choice && v.turn >= slot.since && v.turn <= turn
                    }) && s.status(m.from) == Some(PlayerStatus::Playing)
                })
                .collect();
            if votes.len() * 2 > eligible {
                decided.push(Ruling::Vote {
                    absent,
                    choice,
                    votes,
                });
            }
        }
        for r in decided {
            self.want(r);
        }
    }

    // --- Gates: checks that depend on this peer's clock or history -----------------

    fn ruling_gate(&self, ruling: &Ruling) -> Gate {
        match ruling {
            Ruling::Timeout {
                player,
                owed: Owed::Move,
            } => {
                if self.active_player() != Some(*player) {
                    return Gate::Invalid("that player does not owe a move");
                }
                if self.now.saturating_sub(self.pending.started_at)
                    >= self.genesis.record.turn_timeout_ms
                {
                    Gate::Ripe
                } else {
                    Gate::Hold
                }
            }
            Ruling::Timeout {
                player,
                owed: Owed::Ack,
            } => {
                if *player == self.me {
                    Gate::Invalid("this peer is here and acknowledged")
                } else {
                    Gate::Ripe
                }
            }
            Ruling::Cheat { accused, proof } => self.proof_gate(*accused, proof),
            Ruling::Vote { .. } | Ruling::BotTurn { .. } | Ruling::Return { .. } => Gate::Ripe,
        }
    }

    /// Checks a cheat proof in full: statically, then against this peer's
    /// history and clock.
    fn proof_gate(&self, accused: PlayerId, proof: &CheatProof) -> Gate {
        if let Err(why) = verify_static(&self.genesis.record, &self.game_id, accused, proof) {
            return Gate::Invalid(why);
        }
        match proof {
            CheatProof::OutOfTurn { mv } | CheatProof::IllegalMove { mv, .. } => {
                let m = mv.as_move().expect("checked statically");
                if m.turn == 0 {
                    return Gate::Invalid("turn 0");
                }
                if m.turn > self.ledger.pending_turn() {
                    return Gate::Hold;
                }
                if self.ledger.hash_at(m.turn - 1) != Some(m.prev_state_hash) {
                    return Gate::Invalid("the move is not on this game's history");
                }
                let Some(s) = self.ledger.state_at(&self.rules, m.turn - 1) else {
                    return Gate::Invalid("cannot rebuild the state before the move");
                };
                let its_turn = s.active(&self.rules) == Some(accused)
                    && s.status(accused) == Some(PlayerStatus::Playing);
                match proof {
                    CheatProof::OutOfTurn { .. } => {
                        if its_turn {
                            Gate::Invalid("it was the accused's turn")
                        } else {
                            Gate::Ripe
                        }
                    }
                    CheatProof::IllegalMove { rolls, .. } => {
                        if !its_turn {
                            return Gate::Ripe;
                        }
                        let Some(outcomes) = self.outcomes_from_evidence(&m.roll_indexes, rolls)
                        else {
                            return Gate::Invalid("the proof lacks the move's dice");
                        };
                        let too_many = outcomes.len() as u64 > self.rules.max_rolls(&s.game) as u64;
                        if too_many
                            || self
                                .rules
                                .apply(&s.game, accused, &m.move_data, &outcomes)
                                .is_err()
                        {
                            Gate::Ripe
                        } else {
                            Gate::Invalid("the move is legal")
                        }
                    }
                    _ => unreachable!(),
                }
            }
            CheatProof::WithheldReveal { roll } => {
                let r = roll.as_roll().expect("checked statically");
                let Some(rec) = self.ledger.roll(r.roll_index) else {
                    return Gate::Hold;
                };
                if rec.msg != **roll {
                    return Gate::Invalid("not the ROLL this peer knows");
                }
                if rec.reveals.contains_key(&accused) {
                    return Gate::Invalid("the accused did reveal");
                }
                if !self.ledger.pending_roll_indexes().contains(&r.roll_index) {
                    return Gate::Invalid("the roll is no longer in play");
                }
                let seen = self
                    .pending
                    .roll_seen_at
                    .get(&r.roll_index)
                    .copied()
                    .unwrap_or(self.pending.started_at);
                if self.now.saturating_sub(seen) >= self.genesis.record.reveal_timeout_ms {
                    Gate::Ripe
                } else {
                    Gate::Hold
                }
            }
            CheatProof::Equivocation { .. }
            | CheatProof::OmittedRoll { .. }
            | CheatProof::BadLink { .. }
            | CheatProof::BadRoll { .. } => Gate::Ripe,
        }
    }

    /// Roll outcomes computed only from signed evidence, every link checked
    /// against the chains.
    fn outcomes_from_evidence(
        &self,
        indexes: &[RollIndex],
        evidence: &[SignedMessage],
    ) -> Option<Vec<Roll>> {
        let genuine =
            |m: &SignedMessage| m.body.game_id() == &self.game_id && m.verify(&self.genesis.record);
        let mut out = Vec::new();
        for &k in indexes {
            let roll = evidence
                .iter()
                .find(|m| m.as_roll().is_some_and(|r| r.roll_index == k) && genuine(m))?;
            let req = roll.as_roll()?;
            let mut links = Vec::new();
            for p in &req.participants {
                let rv = evidence.iter().find(|m| {
                    m.from == *p && m.as_reveal().is_some_and(|r| r.roll_index == k) && genuine(m)
                })?;
                let link = rv.as_reveal()?.link;
                self.ledger.chains().check(*p, k, &link).ok()?;
                links.push(link);
            }
            out.push(Roll {
                index: k,
                seed: super::dice::combine_links(&links, &self.game_id, k),
            });
        }
        Some(out)
    }

    // --- The turn ---------------------------------------------------------------------

    /// Picks the entry for the turn being played: a move first, then the
    /// ruling with the lowest hash.
    fn choose(&mut self) {
        let best = self
            .pending
            .candidates
            .values()
            .min_by_key(|c| (c.priority, c.entry_hash))
            .map(|c| c.entry_hash);
        if best == self.pending.chosen || self.end.is_some() {
            return;
        }
        match best {
            Some(h) => self.adopt(h),
            None => self.pending.chosen = None,
        }
    }

    /// Makes `h` this peer's entry for the turn: writes it to disk, then
    /// acknowledges it.
    fn adopt(&mut self, h: Hash) {
        self.pending.chosen = Some(h);
        self.pending.chosen_at = self.now;
        let c = &self.pending.candidates[&h];
        let entry = LogEntry {
            turn: self.pending.turn,
            proposal: c.msg.clone(),
            rolls: self
                .ledger
                .roll_evidence(&self.ledger.pending_roll_indexes()),
            anchors: self.ledger.pending_anchors().to_vec(),
            acks: Vec::new(),
            state_hash: c.state_hash,
        };
        let kind = EntryKind::of(&c.msg).expect("a proposal");
        let proposer = c.msg.from;
        let ack = Ack {
            game_id: self.game_id,
            turn: self.pending.turn,
            entry_hash: c.entry_hash,
            state_hash: c.state_hash,
        };
        self.persist(Record::Entry(entry));
        self.events.push(Event::EntryApplied {
            turn: self.pending.turn,
            kind,
            proposer,
        });
        self.publish(Body::Ack(ack));
    }

    /// The players whose ACK reaches candidate `h`'s state, among those
    /// still in the game after it.
    fn matching_acks(&self, h: &Hash) -> BTreeSet<PlayerId> {
        let c = &self.pending.candidates[h];
        let eligible: BTreeSet<PlayerId> = c.state.eligible().collect();
        self.pending
            .acks
            .iter()
            .filter(|(p, m)| {
                eligible.contains(p) && m.as_ack().is_some_and(|a| a.state_hash == c.state_hash)
            })
            .map(|(p, _)| *p)
            .collect()
    }

    /// Whether candidate `h` has the ACKs to end the turn: a majority of the
    /// players still in the game, and every connected one. With
    /// `without_me`, the majority must come from the other peers alone (so
    /// some of them may already have ended the turn with it), and this
    /// peer's own ACK is not required.
    fn is_decided(&self, h: &Hash, without_me: bool) -> bool {
        let c = &self.pending.candidates[h];
        let eligible: BTreeSet<PlayerId> = c.state.eligible().collect();
        let mut matching = self.matching_acks(h);
        if without_me {
            matching.remove(&self.me);
        }
        if matching.len() < c.state.quorum() {
            return false;
        }
        if without_me && eligible.contains(&self.me) {
            matching.insert(self.me);
        }
        let timeout = self.genesis.record.turn_timeout_ms;
        let stalled =
            self.now.saturating_sub(self.pending.chosen_at) >= timeout && eligible.len() > 2;
        eligible.iter().all(|p| {
            if matching.contains(p) {
                return true;
            }
            if *p == self.me {
                return false;
            }
            let Some(l) = self.links.get(p) else {
                return true;
            };
            let excused = l
                .desynced_since
                .is_some_and(|t| self.now.saturating_sub(t) >= timeout)
                || stalled;
            !l.connected || excused
        })
    }

    /// Ends the turn once an entry has the ACKs it needs. Usually that is
    /// this peer's own choice; but if a majority of the other peers, every
    /// connected one among them, already settled on another valid candidate
    /// (their choices raced), that entry may already be final for them: this
    /// peer adopts it. Its own ACK never counts toward that majority, so two
    /// peers cannot swap to each other's choice and fork.
    fn check_completion(&mut self) -> bool {
        let Some(chosen) = self.pending.chosen else {
            return false;
        };
        if self.is_decided(&chosen, false) {
            let matching = self.matching_acks(&chosen);
            self.complete(Some(matching));
            return true;
        }
        let other = self
            .pending
            .candidates
            .keys()
            .copied()
            .find(|h| *h != chosen && self.is_decided(h, true));
        let Some(h) = other else { return false };
        self.adopt(h);
        if !self.is_decided(&h, false) {
            return false;
        }
        let matching = self.matching_acks(&h);
        self.complete(Some(matching));
        true
    }

    /// Appends the chosen entry to the log. `matching` is `None` when the
    /// turn is completed without a majority (two players, ACK timeout).
    fn complete(&mut self, matching: Option<BTreeSet<PlayerId>>) {
        let Some(h) = self.pending.chosen else { return };
        let c = self
            .pending
            .candidates
            .remove(&h)
            .expect("chosen is a candidate");
        let acks: Vec<SignedMessage> = self
            .pending
            .acks
            .iter()
            .filter(|(p, m)| {
                matching.as_ref().is_none_or(|s| s.contains(p))
                    && m.as_ack().is_some_and(|a| a.state_hash == c.state_hash)
            })
            .map(|(_, m)| m.clone())
            .collect();
        let before = self.state().players.clone();
        let my_lost = self.pending.my_move.is_some_and(|m| m != c.entry_hash);
        let entry = self
            .ledger
            .commit(&self.rules, c.msg, c.state, c.state_hash, acks)
            .clone();
        if my_lost {
            self.events.push(Event::MoveDiscarded { turn: entry.turn });
        }
        self.persist_entry(entry.clone());
        self.after_commit(entry, before);
    }

    fn persist(&mut self, record: Record) {
        if let Err(e) = self.store.append(&record) {
            self.events
                .push(Event::Warning(format!("could not save the log: {e}")));
        }
    }

    fn persist_entry(&mut self, entry: LogEntry) {
        let turn = entry.turn;
        self.persist(Record::Entry(entry));
        if turn.is_multiple_of(SNAPSHOT_EVERY) {
            if let Some((t, snap)) = self.ledger.latest_snapshot() {
                if t == turn {
                    let record = Record::Snapshot {
                        turn,
                        state: state_bytes(&self.rules, &snap.state),
                        carried: snap.carried.clone(),
                    };
                    self.persist(record);
                }
            }
        }
    }

    fn after_commit(&mut self, entry: LogEntry, before: Vec<super::state::PlayerSlot>) {
        let kind = EntryKind::of(&entry.proposal).expect("a proposal");
        self.events.push(Event::TurnCompleted {
            turn: entry.turn,
            kind,
            proposer: entry.proposal.from,
            state_hash: entry.state_hash,
        });
        let after = self.state().players.clone();
        for (b, a) in before.iter().zip(after.iter()) {
            if b.status != a.status {
                self.events.push(Event::StatusChanged {
                    player: a.id,
                    status: a.status,
                });
            }
        }
        self.reset_pending();
        self.generation += 1;
        if self.end.is_none() && self.state().is_over(&self.rules) {
            self.end = Some(GameEnd::Finished);
            self.events.push(Event::GameOver(GameEnd::Finished));
        }
    }

    fn reset_pending(&mut self) {
        let old = std::mem::replace(
            &mut self.pending,
            Pending::new(self.ledger.pending_turn(), self.now),
        );
        // Rolls carried into the new turn keep their reveal timers.
        for k in self.ledger.pending_roll_indexes() {
            if let Some(t) = old.roll_seen_at.get(&k) {
                self.pending.roll_seen_at.insert(k, *t);
            }
        }
    }

    // --- Doing what is due -------------------------------------------------------------

    fn settle(&mut self) {
        for _ in 0..256 {
            let start = self.generation;
            let waiting = std::mem::take(&mut self.pending.waiting);
            for m in waiting {
                self.consider(m);
            }
            let future = std::mem::take(&mut self.future);
            for (conn, m) in future {
                self.dispatch(conn, m);
            }
            self.choose();
            self.check_completion();
            self.automate();
            if self.generation == start {
                break;
            }
        }
    }

    fn automate(&mut self) {
        if self.end.is_some() {
            return;
        }
        self.renew_chain();
        let now = self.now;
        let timeout = self.genesis.record.turn_timeout_ms;
        let s = self.state();
        let active = s.active(&self.rules);
        let eligible = s.eligible_count();
        let my_status = s.status(self.me);

        // Long absences: the others may vote.
        if eligible >= 3 {
            let gone: Vec<PlayerId> = self
                .links
                .iter()
                .filter(|(p, l)| {
                    !l.connected
                        && !l.absence_reported
                        && s.status(**p) == Some(PlayerStatus::Playing)
                        && now.saturating_sub(l.since) >= timeout
                })
                .map(|(p, _)| *p)
                .collect();
            for p in gone {
                self.links.get_mut(&p).expect("listed").absence_reported = true;
                self.events.push(Event::LongAbsence { player: p });
            }
        }

        // Back from being skipped or played by a bot.
        if matches!(
            my_status,
            Some(PlayerStatus::Skipped) | Some(PlayerStatus::Bot)
        ) {
            self.want(Ruling::Return { player: self.me });
        }

        // Withheld reveals.
        for k in self.ledger.pending_roll_indexes() {
            let Some(rec) = self.ledger.roll(k) else {
                continue;
            };
            if rec.is_complete() {
                continue;
            }
            let seen = self.pending.roll_seen_at.get(&k).copied().unwrap_or(now);
            if now.saturating_sub(seen) < self.genesis.record.reveal_timeout_ms {
                continue;
            }
            let roll = rec.msg.clone();
            let missing: Vec<PlayerId> = rec.missing().filter(|p| *p != self.me).collect();
            for p in missing {
                self.report(
                    p,
                    CheatProof::WithheldReveal {
                        roll: Box::new(roll.clone()),
                    },
                );
            }
        }

        if let Some(h) = self.pending.chosen {
            // Two players: the other owes an ACK past the timeout.
            let c = &self.pending.candidates[&h];
            let eligible_after: Vec<PlayerId> = c.state.eligible().collect();
            if eligible_after.len() == 2 && now.saturating_sub(self.pending.chosen_at) >= timeout {
                let other = eligible_after.iter().copied().find(|p| *p != self.me);
                if let Some(other) = other {
                    let acked =
                        self.pending.acks.get(&other).is_some_and(|m| {
                            m.as_ack().is_some_and(|a| a.state_hash == c.state_hash)
                        });
                    if !acked && eligible_after.contains(&self.me) {
                        self.complete(None);
                        self.want(Ruling::Timeout {
                            player: other,
                            owed: Owed::Ack,
                        });
                    }
                }
            }
        } else if let Some(a) = active {
            // The active player owes a move past the timeout.
            let has_move = self.pending.candidates.values().any(|c| c.priority == 0);
            if a != self.me && !has_move && now.saturating_sub(self.pending.started_at) >= timeout {
                self.propose(Ruling::Timeout {
                    player: a,
                    owed: Owed::Move,
                });
            }
            // A bot's turn, run by the referee.
            let s = self.state();
            if s.status(a) == Some(PlayerStatus::Bot) && s.referee() == Some(self.me) {
                let indexes = self.ledger.pending_roll_indexes();
                let all_done = indexes
                    .iter()
                    .all(|k| self.ledger.roll(*k).is_some_and(|r| r.is_complete()));
                let needed = self.rules.bot_rolls(&s.game, a) as usize;
                if all_done && indexes.len() < needed {
                    let _ = self.begin_roll();
                } else if all_done && indexes.len() == needed {
                    self.propose(Ruling::BotTurn { player: a });
                }
            }
        }

        // Rulings this peer wants: forfeits, votes, returns.
        let wanted = std::mem::take(&mut self.wanted);
        for w in wanted {
            if !self.still_wanted(&w) {
                continue;
            }
            if matches!(self.ruling_gate(&w), Gate::Ripe) {
                self.propose(w.clone());
            }
            self.wanted.push(w);
        }
    }

    fn still_wanted(&self, w: &Ruling) -> bool {
        let s = self.state();
        let not_out =
            |p: PlayerId| matches!(s.status(p), Some(st) if st != PlayerStatus::Forfeited);
        match w {
            Ruling::Cheat { accused, .. } => not_out(*accused),
            Ruling::Timeout { player, .. } => not_out(*player) && s.eligible_count() == 2,
            Ruling::Vote { absent, choice, .. } => {
                let target = if *choice == VoteChoice::Bot {
                    PlayerStatus::Bot
                } else {
                    PlayerStatus::Skipped
                };
                not_out(*absent) && s.status(*absent) != Some(target)
            }
            Ruling::Return { player } => matches!(
                s.status(*player),
                Some(PlayerStatus::Skipped) | Some(PlayerStatus::Bot)
            ),
            Ruling::BotTurn { .. } => false,
        }
    }

    /// Proposes a ruling for the turn being played, once, unless an equal
    /// ruling is already a candidate.
    fn propose(&mut self, ruling: Ruling) {
        if self.end.is_some() || self.state().is_over(&self.rules) {
            return;
        }
        let key = ruling.to_bytes();
        if self.pending.proposed.contains(&key) {
            return;
        }
        let duplicate = self
            .pending
            .candidates
            .values()
            .map(|c| &c.msg)
            .chain(self.pending.waiting.iter())
            .any(|m| matches!(&m.body, Body::Ruling(r) if r.ruling == ruling));
        if duplicate {
            return;
        }
        self.pending.proposed.insert(key);
        let roll_indexes = if matches!(ruling, Ruling::BotTurn { .. }) {
            self.ledger.pending_roll_indexes()
        } else {
            Vec::new()
        };
        self.publish(Body::Ruling(RulingMsg {
            game_id: self.game_id,
            turn: self.ledger.pending_turn(),
            prev_state_hash: self.ledger.state_hash(),
            ruling,
            roll_indexes,
        }));
    }

    /// Commits to a fresh dice chain when 100 links of the current one
    /// remain. The secret reaches the disk before the anchor is sent.
    fn renew_chain(&mut self) {
        let latest = self.secrets.chains.last().expect("at least one chain");
        let end = latest.base() + latest.length();
        let used = self.ledger.next_roll_index() - 1;
        if end.saturating_sub(used) > RENEW_WHEN_LINKS_REMAIN {
            return;
        }
        let chain = HashChain::generate(self.me, end, self.genesis.record.chain_length);
        let anchor = chain.anchor();
        self.secrets.chains.push(chain);
        self.secrets
            .chains
            .retain(|c| c.base() + c.length() >= used || c.base() >= end);
        if let Err(e) = self.store.save_secrets(&self.secrets) {
            self.secrets.chains.pop();
            self.events.push(Event::Warning(format!(
                "could not save the new dice chain: {e}"
            )));
            return;
        }
        self.publish(Body::NewAnchor(NewAnchor {
            game_id: self.game_id,
            anchor,
            first_roll_index: end + 1,
        }));
    }
}

fn msg_is_new(seen: &HashSet<Hash>, m: &SignedMessage) -> bool {
    !seen.contains(&m.hash())
}

/// Checks that the genesis record is signed by everyone, matches the rules,
/// and lists this player with these secrets.
fn check_setup<R: GameRules>(
    rules: &R,
    genesis: &SignedGenesis,
    secrets: &PlayerSecrets,
) -> Result<(), PeerError> {
    genesis.verify()?;
    let record = &genesis.record;
    if record.rules_version != rules.rules_version() {
        return Err(GenesisError::WrongRulesVersion {
            ours: rules.rules_version(),
            theirs: record.rules_version,
        }
        .into());
    }
    if initial_state_hash(rules, record) != record.initial_state_hash {
        return Err(GenesisError::WrongInitialState.into());
    }
    let p = record.player(secrets.player).ok_or(PeerError::NotInGame)?;
    let first = secrets.chains.first().ok_or(PeerError::WrongSecrets)?;
    if p.public_key != secrets.key.public() {
        return Err(PeerError::WrongSecrets);
    }
    // Used-up chains are dropped, so the genesis chain is only there early on.
    if first.base() == 0
        && (first.anchor() != p.chain_anchor || first.length() != record.chain_length)
    {
        return Err(PeerError::WrongSecrets);
    }
    Ok(())
}
