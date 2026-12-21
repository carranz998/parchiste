//! Protocol tests: a simulated network of peers playing a small race game,
//! and every way the protocol says a game can go wrong.

use std::collections::{BTreeMap, BTreeSet};

use super::codec::{Canonical, DecodeResult, Decoder, Encoder};
use super::dice::{ChainBook, ChainError, HashChain};
use super::genesis::GenesisError;
use super::ledger::{Ledger, LogError};
use super::message::{Body, CheatProof, Move, Owed, Ruling};
use super::store::Record;
use super::*;

// --- A small game: roll a die, advance, first to the goal wins ---------------

#[derive(Clone, Debug)]
struct Race {
    goal: i64,
    /// A "modified client": adds this to every advance.
    bonus: i64,
}

impl Default for Race {
    fn default() -> Self {
        Self { goal: 30, bonus: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RaceState {
    order: Vec<PlayerId>,
    pos: BTreeMap<PlayerId, i64>,
    out: BTreeSet<PlayerId>,
    next: u32,
    winner: Option<PlayerId>,
}

impl RaceState {
    fn advance(&mut self) {
        let n = self.order.len() as u32;
        for i in 1..=n {
            let c = (self.next + i) % n;
            if !self.out.contains(&self.order[c as usize]) {
                self.next = c;
                return;
            }
        }
    }
}

impl GameRules for Race {
    type State = RaceState;

    fn rules_version(&self) -> u32 {
        7
    }

    fn initial_state(&self, turn_order: &[PlayerId]) -> RaceState {
        RaceState {
            order: turn_order.to_vec(),
            pos: turn_order.iter().map(|p| (*p, 0)).collect(),
            out: BTreeSet::new(),
            next: 0,
            winner: None,
        }
    }

    fn encode_state(&self, s: &RaceState, e: &mut Encoder) {
        e.list(&s.order, |e, p| {
            e.u32(*p);
        });
        let pos: Vec<(PlayerId, i64)> = s.pos.iter().map(|(p, v)| (*p, *v)).collect();
        e.list(&pos, |e, (p, v)| {
            e.u32(*p).i64(*v);
        });
        let out: Vec<PlayerId> = s.out.iter().copied().collect();
        e.list(&out, |e, p| {
            e.u32(*p);
        });
        e.u32(s.next);
        match s.winner {
            None => e.u8(0),
            Some(w) => e.u8(1).u32(w),
        };
    }

    fn decode_state(&self, d: &mut Decoder) -> DecodeResult<RaceState> {
        Ok(RaceState {
            order: d.list(|d| d.u32())?,
            pos: d.list(|d| Ok((d.u32()?, d.i64()?)))?.into_iter().collect(),
            out: d.list(|d| d.u32())?.into_iter().collect(),
            next: d.u32()?,
            winner: match d.u8()? {
                0 => None,
                _ => Some(d.u32()?),
            },
        })
    }

    fn active_player(&self, s: &RaceState) -> Option<PlayerId> {
        if s.winner.is_some() {
            None
        } else {
            Some(s.order[s.next as usize])
        }
    }

    fn max_rolls(&self, _: &RaceState) -> u32 {
        1
    }

    fn apply(
        &self,
        s: &RaceState,
        player: PlayerId,
        data: &[u8],
        rolls: &[Roll],
    ) -> Result<RaceState, RuleViolation> {
        if rolls.len() != 1 {
            return Err(RuleViolation("roll exactly once".into()));
        }
        let step = match data {
            [0] => rolls[0].die(1, 6) as i64 + self.bonus,
            [1] => 0,
            _ => return Err(RuleViolation("unknown move".into())),
        };
        let mut next = s.clone();
        let p = next
            .pos
            .get_mut(&player)
            .ok_or(RuleViolation("no such player".into()))?;
        *p = p
            .checked_add(step)
            .ok_or(RuleViolation("overflow".into()))?;
        if *p >= self.goal {
            next.winner = Some(player);
        }
        next.advance();
        Ok(next)
    }

    fn pass_turn(&self, s: &RaceState, _: PlayerId) -> RaceState {
        let mut next = s.clone();
        next.advance();
        next
    }

    fn forfeit(&self, s: &RaceState, player: PlayerId) -> RaceState {
        let mut next = s.clone();
        next.out.insert(player);
        let left: Vec<PlayerId> = next
            .order
            .iter()
            .copied()
            .filter(|p| !next.out.contains(p))
            .collect();
        if left.len() == 1 {
            next.winner = Some(left[0]);
        }
        if next.order[next.next as usize] == player {
            next.advance();
        }
        next
    }

    fn bot_move(&self, _: &RaceState, _: PlayerId, _: &[Roll]) -> Vec<u8> {
        vec![0]
    }
}

// --- A simulated network -------------------------------------------------------

type Filter = Box<dyn FnMut(PlayerId, PlayerId, &SignedMessage) -> bool>;

const TURN_TIMEOUT: u64 = 60_000;
const REVEAL_TIMEOUT: u64 = 10_000;

fn settings() -> GameSettings {
    GameSettings {
        turn_timeout_ms: TURN_TIMEOUT,
        reveal_timeout_ms: REVEAL_TIMEOUT,
        timeout_rule: TimeoutRule::Pass,
        chain_length: 200,
    }
}

struct Sim {
    peers: BTreeMap<PlayerId, Peer<Race>>,
    secrets: BTreeMap<PlayerId, PlayerSecrets>,
    stores: BTreeMap<PlayerId, MemoryStore>,
    genesis: SignedGenesis,
    now: u64,
    down: BTreeSet<PlayerId>,
    /// Returns true to drop a message on its way.
    filter: Option<Filter>,
    events: BTreeMap<PlayerId, Vec<Event>>,
}

impl Sim {
    fn new(n: u32, settings: GameSettings) -> Self {
        Self::with_rules(n, settings, |_| Race::default())
    }

    fn with_rules(n: u32, settings: GameSettings, rules_for: impl Fn(PlayerId) -> Race) -> Self {
        let secrets: BTreeMap<PlayerId, PlayerSecrets> = (1..=n)
            .map(|p| (p, PlayerSecrets::generate(p, settings.chain_length)))
            .collect();
        let record = genesis_record(
            &Race::default(),
            secrets.values().map(|s| s.genesis_player()).collect(),
            None,
            &settings,
        );
        let mut genesis = SignedGenesis::unsigned(record.clone());
        for s in secrets.values() {
            genesis
                .add_signature(s.player, record.sign(&s.key))
                .unwrap();
        }
        let mut stores = BTreeMap::new();
        let mut peers = BTreeMap::new();
        for (p, s) in &secrets {
            let store = MemoryStore::new();
            stores.insert(*p, store.clone());
            let peer = Peer::new(
                rules_for(*p),
                genesis.clone(),
                s.clone(),
                Box::new(store),
                PeerConfig::default(),
                0,
            )
            .unwrap();
            peers.insert(*p, peer);
        }
        let mut sim = Self {
            peers,
            secrets,
            stores,
            genesis,
            now: 0,
            down: BTreeSet::new(),
            filter: None,
            events: BTreeMap::new(),
        };
        let ids: Vec<PlayerId> = sim.peers.keys().copied().collect();
        for a in &ids {
            for b in &ids {
                if a != b {
                    sim.peers.get_mut(a).unwrap().on_connected(*b, 0);
                }
            }
        }
        sim.pump();
        sim
    }

    fn ids(&self) -> Vec<PlayerId> {
        self.peers.keys().copied().collect()
    }

    fn up(&self) -> Vec<PlayerId> {
        self.ids()
            .into_iter()
            .filter(|p| !self.down.contains(p))
            .collect()
    }

    fn peer(&mut self, p: PlayerId) -> &mut Peer<Race> {
        self.peers.get_mut(&p).unwrap()
    }

    fn collect_events(&mut self) {
        for (p, peer) in self.peers.iter_mut() {
            self.events
                .entry(*p)
                .or_default()
                .extend(peer.take_events());
        }
    }

    fn pump(&mut self) {
        for _ in 0..100_000 {
            let mut any = false;
            for from in self.ids() {
                let out = self.peer(from).take_outgoing();
                for o in out {
                    any = true;
                    let Outgoing::Send { to, bytes } = o else {
                        continue;
                    };
                    if self.down.contains(&from) || self.down.contains(&to) {
                        continue;
                    }
                    let msg = SignedMessage::from_bytes(&bytes).unwrap();
                    if let Some(f) = self.filter.as_mut() {
                        if f(from, to, &msg) {
                            continue;
                        }
                    }
                    let now = self.now;
                    self.peer(to).on_bytes(from, &bytes, now);
                }
            }
            self.collect_events();
            if !any {
                return;
            }
        }
        panic!("the network never went quiet");
    }

    /// Lets `ms` pass in one-second steps, ticking every peer that is up.
    fn advance(&mut self, ms: u64) {
        let mut left = ms;
        while left > 0 {
            let d = left.min(1000);
            self.now += d;
            left -= d;
            let now = self.now;
            for p in self.up() {
                self.peer(p).tick(now);
            }
            self.pump();
        }
    }

    /// The active player, as the first peer that is up sees it.
    fn active(&self) -> Option<PlayerId> {
        let p = self.up()[0];
        self.peers[&p].active_player()
    }

    fn play_turn(&mut self, data: u8) {
        let p = self.active().expect("a game in progress");
        let now = self.now;
        self.peer(p).start_roll(now).unwrap();
        self.pump();
        self.peer(p).submit_move(vec![data], now).unwrap();
        self.pump();
    }

    /// Plays until the game ends or `max` turns pass; players that are away
    /// are handled by the protocol (timeouts, bots).
    fn play_until_over(&mut self, max: usize) {
        for _ in 0..max {
            let p0 = self.up()[0];
            if self.peers[&p0].game_end().is_some() {
                return;
            }
            match self.active() {
                Some(p) if !self.down.contains(&p) && self.peers[&p].is_my_turn() => {
                    self.play_turn(0)
                }
                _ => self.advance(1000),
            }
        }
    }

    fn assert_in_sync(&self, ids: &[PlayerId]) {
        let first = &self.peers[&ids[0]];
        for p in &ids[1..] {
            let other = &self.peers[p];
            assert_eq!(other.turn(), first.turn(), "player {p} is at another turn");
            assert_eq!(
                other.state_hash(),
                first.state_hash(),
                "player {p} has another state"
            );
        }
    }

    fn sign_as(&self, p: PlayerId, body: Body) -> SignedMessage {
        SignedMessage::sign(p, &self.secrets[&p].key, body)
    }

    fn inject(&mut self, from: PlayerId, to: PlayerId, msg: SignedMessage) {
        let now = self.now;
        self.peer(to).on_message(from, msg, now);
        self.pump();
    }

    /// Cuts a player off cleanly: both sides see the connection close.
    fn disconnect(&mut self, p: PlayerId) {
        self.down.insert(p);
        let now = self.now;
        for q in self.ids() {
            if q != p {
                self.peer(q).on_disconnected(p, now);
                self.peer(p).on_disconnected(q, now);
            }
        }
        self.pump();
    }

    fn reconnect(&mut self, p: PlayerId) {
        self.down.remove(&p);
        let now = self.now;
        for q in self.up() {
            if q != p {
                self.peer(p).on_connected(q, now);
                self.peer(q).on_connected(p, now);
            }
        }
        self.pump();
    }

    fn saw(&self, p: PlayerId, f: impl Fn(&Event) -> bool) -> bool {
        self.events.get(&p).is_some_and(|es| es.iter().any(f))
    }

    fn game(&self, p: PlayerId) -> &RaceState {
        &self.peers[&p].state().game
    }
}

fn forfeited(sim: &Sim, observer: PlayerId, p: PlayerId) -> bool {
    sim.peers[&observer].status(p) == Some(PlayerStatus::Forfeited)
}

// --- Encoding, keys, chains, genesis ------------------------------------------

#[test]
fn messages_round_trip_and_signatures_bind_content() {
    let key = KeyPair::generate();
    let body = Body::Move(Move {
        game_id: [7; 32],
        turn: 3,
        prev_state_hash: [1; 32],
        move_data: vec![1, 2, 3],
        roll_indexes: vec![4, 5],
    });
    let msg = SignedMessage::sign(9, &key, body);
    let bytes = msg.to_bytes();
    assert_eq!(SignedMessage::from_bytes(&bytes).unwrap(), msg);

    let mut longer = bytes.clone();
    longer.push(0);
    assert!(
        SignedMessage::from_bytes(&longer).is_err(),
        "trailing bytes are refused"
    );

    let record = GenesisRecord {
        protocol_version: PROTOCOL_VERSION,
        rules_version: 1,
        players: vec![
            GenesisPlayer {
                id: 9,
                public_key: key.public(),
                chain_anchor: [0; 32],
            },
            GenesisPlayer {
                id: 10,
                public_key: KeyPair::generate().public(),
                chain_anchor: [0; 32],
            },
        ],
        turn_order: vec![9, 10],
        turn_timeout_ms: 1,
        reveal_timeout_ms: 1,
        timeout_rule: TimeoutRule::Pass,
        chain_length: 200,
        initial_state_hash: [0; 32],
    };
    assert!(msg.verify(&record));
    let mut forged = msg.clone();
    forged.from = 10;
    assert!(
        !forged.verify(&record),
        "a message cannot be passed off as another player's"
    );
    let mut edited = msg;
    if let Body::Move(m) = &mut edited.body {
        m.move_data = vec![9];
    }
    assert!(
        !edited.verify(&record),
        "an edited message fails its signature"
    );
}

#[test]
fn hash_chains_reveal_backwards_and_skip_missed_rolls() {
    let chain = HashChain::generate(4, 0, 200);
    let mut book = ChainBook::new(200, [(4, chain.anchor())]);
    for k in [1, 2, 5, 6, 200] {
        let link = chain.link_for(k).unwrap();
        book.check(4, k, &link).unwrap();
        book.record(4, k, link);
    }
    assert_eq!(book.check(4, 201, &[0; 32]), Err(ChainError::NoChain));
    let other = HashChain::generate(5, 0, 200);
    let mut book = ChainBook::new(200, [(4, chain.anchor())]);
    assert_eq!(
        book.check(4, 1, &other.link_for(1).unwrap()),
        Err(ChainError::BadLink)
    );
    // A copy of another player's chain fails: the player ID is in each hash.
    let copy = HashChain::from_secret(4, 0, other.secret(), 200);
    assert_ne!(copy.anchor(), other.anchor());

    let next = HashChain::generate(4, 200, 200);
    assert_eq!(book.add_anchor(4, 201, next.anchor()), Ok(true));
    assert_eq!(
        book.add_anchor(4, 201, [1; 32]),
        Err(ChainError::AnchorConflict)
    );
    book.check(4, 250, &next.link_for(250).unwrap()).unwrap();
}

#[test]
fn dice_are_in_range_and_depend_on_every_link() {
    let a = Roll {
        index: 1,
        seed: [3; 32],
    };
    let mut seen = BTreeSet::new();
    for j in 1..200 {
        let d = a.die(j, 6);
        assert!((1..=6).contains(&d));
        seen.insert(d);
    }
    assert_eq!(seen.len(), 6);
    let s1 = dice::combine_links(&[[1; 32], [2; 32]], &[0; 32], 1);
    let s2 = dice::combine_links(&[[1; 32], [3; 32]], &[0; 32], 1);
    let s3 = dice::combine_links(&[[1; 32], [2; 32]], &[0; 32], 2);
    assert!(s1 != s2 && s1 != s3);
}

#[test]
fn genesis_needs_every_signature_and_fixes_the_game_id() {
    let s1 = PlayerSecrets::generate(1, 200);
    let s2 = PlayerSecrets::generate(2, 200);
    let record = genesis_record(
        &Race::default(),
        vec![s2.genesis_player(), s1.genesis_player()],
        None,
        &settings(),
    );
    assert_eq!(record.turn_order, vec![1, 2]);
    let mut g = SignedGenesis::unsigned(record.clone());
    g.add_signature(1, record.sign(&s1.key)).unwrap();
    assert_eq!(g.verify(), Err(GenesisError::MissingSignature(2)));
    assert_eq!(
        g.add_signature(2, record.sign(&s1.key)),
        Err(GenesisError::BadSignature(2))
    );
    g.add_signature(2, record.sign(&s2.key)).unwrap();
    g.verify().unwrap();

    let mut other = record.clone();
    other.turn_timeout_ms += 1;
    assert_ne!(other.game_id(), record.game_id());
}

// --- Normal play ---------------------------------------------------------------------

#[test]
fn three_players_play_to_the_end_in_lockstep() {
    let mut sim = Sim::new(3, settings());
    sim.play_until_over(500);
    let ids = sim.ids();
    sim.assert_in_sync(&ids);
    for p in &ids {
        assert_eq!(sim.peers[p].game_end(), Some(&GameEnd::Finished));
        assert!(sim.saw(*p, |e| matches!(e, Event::GameOver(GameEnd::Finished))));
    }
    let winner = sim.game(1).winner.unwrap();
    assert!(sim.game(1).pos[&winner] >= 30);
    // Every turn is a move with an ACK from everyone.
    for e in sim.peers[&1].log() {
        assert!(matches!(e.proposal.body, Body::Move(_)));
        assert_eq!(e.acks.len(), 3);
    }
}

#[test]
fn moves_must_use_the_turns_roll_and_illegal_moves_are_not_sent() {
    let mut sim = Sim::new(2, settings());
    let now = sim.now;
    assert!(matches!(
        sim.peer(1).submit_move(vec![0], now),
        Err(PeerError::Rejected(_))
    ));
    assert!(matches!(
        sim.peer(2).start_roll(now),
        Err(PeerError::NotYourTurn)
    ));
    sim.peer(1).start_roll(now).unwrap();
    sim.pump();
    assert!(matches!(
        sim.peer(1).start_roll(now),
        Err(PeerError::TooManyRolls)
    ));
    assert!(matches!(
        sim.peer(1).submit_move(vec![9], now),
        Err(PeerError::Rejected(_))
    ));
    sim.peer(1).submit_move(vec![0], now).unwrap();
    sim.pump();
    assert_eq!(sim.peers[&2].turn(), 1);
    sim.assert_in_sync(&[1, 2]);
}

#[test]
fn dice_chains_are_renewed_before_they_run_out() {
    let mut s = settings();
    s.chain_length = 120;
    let mut sim = Sim::with_rules(2, s, |_| Race {
        goal: i64::MAX,
        bonus: 0,
    });
    for _ in 0..150 {
        sim.play_turn(0);
    }
    sim.assert_in_sync(&[1, 2]);
    assert_eq!(sim.peers[&1].turn(), 150);
    let anchors: usize = sim.peers[&1].log().iter().map(|e| e.anchors.len()).sum();
    // 100 links left at roll 20 and again at roll 140: two renewals each.
    assert_eq!(anchors, 4, "each player sent two NEW_ANCHORs");
    let secrets = sim.stores[&1].secrets().unwrap();
    assert!(secrets.chains.iter().any(|c| c.base() == 240));
    assert!(
        secrets.chains.iter().all(|c| c.base() + c.length() >= 149),
        "used-up chains are dropped"
    );
}

// --- Cheating -----------------------------------------------------------------------

#[test]
fn different_moves_to_different_peers_forfeit_the_sender() {
    let mut sim = Sim::new(3, settings());
    let now = sim.now;
    sim.peer(1).start_roll(now).unwrap();
    sim.pump();
    let game_id = sim.genesis.game_id();
    let prev = sim.peers[&2].state_hash();
    let rolls = vec![1];
    let m1 = sim.sign_as(
        1,
        Body::Move(Move {
            game_id,
            turn: 1,
            prev_state_hash: prev,
            move_data: vec![0],
            roll_indexes: rolls.clone(),
        }),
    );
    let m2 = sim.sign_as(
        1,
        Body::Move(Move {
            game_id,
            turn: 1,
            prev_state_hash: prev,
            move_data: vec![1],
            roll_indexes: rolls,
        }),
    );
    // Player 1's own peer is the cheat's tool: keep it out of the way.
    sim.down.insert(1);
    sim.inject(1, 2, m1);
    sim.inject(1, 3, m2);
    sim.advance(1000);
    for p in [2, 3] {
        assert!(forfeited(&sim, p, 1), "player {p} should see 1 forfeit");
        assert!(sim.saw(p, |e| matches!(e, Event::CheatDetected { accused: 1, .. })));
    }
    sim.assert_in_sync(&[2, 3]);
    let last = sim.peers[&2].log().last().unwrap().clone();
    assert!(matches!(
        &last.proposal.body,
        Body::Ruling(r) if matches!(&r.ruling, Ruling::Cheat { accused: 1, proof: CheatProof::Equivocation { .. } })
    ));
    // The game goes on between the others.
    sim.play_turn(0);
    sim.assert_in_sync(&[2, 3]);
}

#[test]
fn an_illegal_move_is_proof_of_cheating() {
    let mut sim = Sim::new(3, settings());
    let now = sim.now;
    sim.peer(1).start_roll(now).unwrap();
    sim.pump();
    let bad = sim.sign_as(
        1,
        Body::Move(Move {
            game_id: sim.genesis.game_id(),
            turn: 1,
            prev_state_hash: sim.peers[&2].state_hash(),
            move_data: vec![42],
            roll_indexes: vec![1],
        }),
    );
    sim.inject(1, 2, bad);
    for p in [1, 2, 3] {
        assert!(forfeited(&sim, p, 1), "player {p} should see 1 forfeit");
    }
    sim.assert_in_sync(&[1, 2, 3]);
    assert_eq!(
        sim.game(2).pos[&1],
        0,
        "a rejected move changes no one's state"
    );
}

#[test]
fn a_move_out_of_turn_is_proof_of_cheating() {
    let mut sim = Sim::new(3, settings());
    let mv = sim.sign_as(
        3,
        Body::Move(Move {
            game_id: sim.genesis.game_id(),
            turn: 1,
            prev_state_hash: sim.peers[&1].state_hash(),
            move_data: vec![1],
            roll_indexes: vec![],
        }),
    );
    sim.inject(3, 1, mv);
    for p in [1, 2] {
        assert!(forfeited(&sim, p, 3));
    }
    sim.assert_in_sync(&[1, 2, 3]);
}

#[test]
fn a_forged_message_is_dropped() {
    let mut sim = Sim::new(2, settings());
    let mut mv = sim.sign_as(
        2,
        Body::Move(Move {
            game_id: sim.genesis.game_id(),
            turn: 1,
            prev_state_hash: sim.peers[&1].state_hash(),
            move_data: vec![1],
            roll_indexes: vec![],
        }),
    );
    mv.from = 1; // signed by 2, claimed as 1
    sim.inject(2, 1, mv);
    assert!(sim.saw(
        1,
        |e| matches!(e, Event::Rejected { reason, .. } if reason == "bad signature")
    ));
    assert_eq!(sim.peers[&1].turn(), 0);
    assert_eq!(sim.peers[&1].status(2), Some(PlayerStatus::Playing));
}

#[test]
fn a_fake_dice_link_is_proof_of_cheating() {
    let mut sim = Sim::new(3, settings());
    // Player 2's real reveal never leaves; a fake one does.
    sim.filter = Some(Box::new(|from, _, m| {
        from == 2 && matches!(m.body, Body::DiceReveal(_))
    }));
    let now = sim.now;
    sim.peer(1).start_roll(now).unwrap();
    sim.pump();
    let fake = sim.sign_as(
        2,
        Body::DiceReveal(message::DiceReveal {
            game_id: sim.genesis.game_id(),
            turn: 1,
            roll_index: 1,
            link: [0xAB; 32],
        }),
    );
    sim.filter = None;
    sim.inject(2, 1, fake);
    for p in [1, 3] {
        assert!(forfeited(&sim, p, 2), "player {p} should see 2 forfeit");
    }
}

#[test]
fn a_withheld_reveal_forfeits_after_the_reveal_timeout() {
    let mut sim = Sim::new(3, settings());
    sim.filter = Some(Box::new(|from, _, m| {
        from == 3 && matches!(m.body, Body::DiceReveal(_))
    }));
    let now = sim.now;
    sim.peer(1).start_roll(now).unwrap();
    sim.pump();
    sim.advance(REVEAL_TIMEOUT - 2000);
    assert!(!forfeited(&sim, 1, 3), "not before the timeout");
    sim.advance(3000);
    for p in [1, 2] {
        assert!(forfeited(&sim, p, 3), "player {p} should see 3 forfeit");
    }
    // Player 1 is still to play and rolls again without player 3.
    sim.filter = None;
    assert_eq!(sim.active(), Some(1));
    sim.play_turn(0);
    sim.assert_in_sync(&[1, 2]);
}

#[test]
fn a_roll_with_one_participant_is_proof_of_cheating() {
    let mut sim = Sim::new(3, settings());
    let roll = sim.sign_as(
        1,
        Body::Roll(message::RollRequest {
            game_id: sim.genesis.game_id(),
            turn: 1,
            roll_index: 1,
            participants: vec![1],
        }),
    );
    sim.inject(1, 2, roll);
    assert!(forfeited(&sim, 2, 1));
    assert!(forfeited(&sim, 3, 1));
}

#[test]
fn a_modified_client_is_found_by_its_state_hash() {
    // Two players: a dispute ends the game.
    let mut sim = Sim::with_rules(2, settings(), |p| Race {
        goal: 30,
        bonus: if p == 2 { 5 } else { 0 },
    });
    sim.play_turn(0);
    for p in [1, 2] {
        assert!(sim.saw(p, |e| matches!(e, Event::StateMismatch { .. })));
        assert!(matches!(
            sim.peers[&p].game_end(),
            Some(GameEnd::Dispute { .. })
        ));
    }

    // Three players: the honest majority goes on once the odd peer is
    // excused after the timeout.
    let mut sim = Sim::with_rules(3, settings(), |p| Race {
        goal: 1000,
        bonus: if p == 3 { 5 } else { 0 },
    });
    sim.play_turn(0);
    assert!(sim.saw(1, |e| matches!(e, Event::StateMismatch { player: 3, .. })));
    assert_eq!(sim.peers[&1].turn(), 0, "play pauses on a mismatch");
    sim.advance(TURN_TIMEOUT + 1000);
    assert_eq!(sim.peers[&1].turn(), 1);
    sim.assert_in_sync(&[1, 2]);
}

// --- Disconnects ---------------------------------------------------------------------

#[test]
fn a_returning_peer_catches_up_and_skips_missed_links() {
    let mut sim = Sim::new(3, settings());
    sim.play_turn(0);
    sim.disconnect(3);
    // Player 3's turn: wait for the timeout, which passes the turn.
    while sim.peers[&1].turn() < 6 {
        if sim.active() == Some(3) {
            sim.advance(TURN_TIMEOUT + 1000);
        } else {
            sim.play_turn(0);
        }
    }
    assert_eq!(sim.peers[&3].turn(), 1);
    assert!(sim.peers[&1]
        .log()
        .iter()
        .any(|e| matches!(&e.proposal.body, Body::Ruling(r) if matches!(r.ruling, Ruling::Timeout { player: 3, owed: Owed::Move }))));
    sim.reconnect(3);
    sim.assert_in_sync(&[1, 2, 3]);
    assert!(sim.saw(3, |e| matches!(e, Event::Synced { .. })));
    // Player 3 rolls again: its next link skips the rolls it missed.
    while sim.active() != Some(3) {
        sim.play_turn(0);
    }
    sim.play_turn(0);
    sim.assert_in_sync(&[1, 2, 3]);
}

#[test]
fn rolls_wait_for_two_connected_players() {
    let mut sim = Sim::new(2, settings());
    sim.disconnect(2);
    let now = sim.now;
    assert!(matches!(
        sim.peer(1).start_roll(now),
        Err(PeerError::NotEnoughPlayers)
    ));
}

#[test]
fn two_players_and_one_goes_silent_owing_an_ack() {
    let mut sim = Sim::new(2, settings());
    let now = sim.now;
    sim.peer(1).start_roll(now).unwrap();
    sim.pump();
    sim.down.insert(2); // silent, no clean close
    sim.peer(1).submit_move(vec![0], now).unwrap();
    sim.pump();
    assert_eq!(sim.peers[&1].turn(), 0);
    sim.advance(TURN_TIMEOUT + 2000);
    assert!(forfeited(&sim, 1, 2));
    assert_eq!(sim.peers[&1].game_end(), Some(&GameEnd::Finished));
    assert_eq!(sim.game(1).winner, Some(1));
    // The log still checks out, the short-acknowledged turn included.
    let saved = sim.stores[&1].saved_game().unwrap();
    Ledger::from_log(
        &Race::default(),
        &saved.genesis.record,
        &saved.entries,
        None,
        false,
    )
    .unwrap();
}

#[test]
fn two_players_and_the_active_one_goes_silent() {
    let mut sim = Sim::new(2, settings());
    sim.play_turn(0); // player 1 moved, player 2 is active
    sim.down.insert(2);
    sim.advance(TURN_TIMEOUT + 2000);
    assert!(forfeited(&sim, 1, 2));
    assert_eq!(sim.peers[&1].game_end(), Some(&GameEnd::Finished));
}

#[test]
fn a_partition_minority_cannot_continue() {
    let mut sim = Sim::new(5, settings());
    // {1, 2} split from {3, 4, 5}.
    sim.filter = Some(Box::new(|from, to, _| (from <= 2) != (to <= 2)));
    for (a, b) in [(1, 3), (1, 4), (1, 5), (2, 3), (2, 4), (2, 5)] {
        let now = sim.now;
        sim.peer(a).on_disconnected(b, now);
        sim.peer(b).on_disconnected(a, now);
    }
    // Player 1 is active, in the minority: it may roll with player 2 and
    // move, but the turn can never complete.
    let now = sim.now;
    sim.peer(1).start_roll(now).unwrap();
    sim.pump();
    sim.peer(1).submit_move(vec![0], now).unwrap();
    sim.pump();
    sim.advance(5000);
    assert_eq!(sim.peers[&1].turn(), 0, "two of five is no majority");
    // The majority times player 1 out and goes on.
    sim.advance(TURN_TIMEOUT);
    assert_eq!(sim.peers[&3].turn(), 1);
    sim.assert_in_sync(&[3, 4, 5]);
}

#[test]
fn a_long_absence_is_voted_on_and_a_bot_plays() {
    let mut s = settings();
    s.timeout_rule = TimeoutRule::Pass;
    let mut sim = Sim::with_rules(3, s, |_| Race {
        goal: 1000,
        bonus: 0,
    });
    sim.play_turn(0);
    sim.disconnect(3);
    sim.advance(TURN_TIMEOUT + 1000);
    assert!(sim.saw(1, |e| matches!(e, Event::LongAbsence { player: 3 })));
    let now = sim.now;
    sim.peer(1).vote(3, VoteChoice::Bot, now).unwrap();
    sim.pump();
    assert_eq!(
        sim.peers[&1].status(3),
        Some(PlayerStatus::Playing),
        "one vote is no majority"
    );
    sim.peer(2).vote(3, VoteChoice::Bot, now).unwrap();
    sim.pump();
    assert_eq!(sim.peers[&1].status(3), Some(PlayerStatus::Bot));
    // Play a full round: the bot takes player 3's turn.
    let start = sim.peers[&1].turn();
    while sim.peers[&1].turn() < start + 4 {
        if sim.active() == Some(3) {
            sim.advance(1000);
        } else {
            sim.play_turn(0);
        }
    }
    assert!(sim.peers[&1]
        .log()
        .iter()
        .any(|e| matches!(&e.proposal.body, Body::Ruling(r) if matches!(r.ruling, Ruling::BotTurn { player: 3 }))));
    assert!(sim.game(1).pos[&3] > 0, "the bot moved");
    sim.assert_in_sync(&[1, 2]);
    // Player 3 comes back and takes over again.
    sim.reconnect(3);
    sim.advance(1000);
    sim.assert_in_sync(&[1, 2, 3]);
    assert_eq!(sim.peers[&1].status(3), Some(PlayerStatus::Playing));
}

#[test]
fn skip_timeout_rule_skips_until_return() {
    let mut s = settings();
    s.timeout_rule = TimeoutRule::Skip;
    let mut sim = Sim::with_rules(3, s, |_| Race {
        goal: 1000,
        bonus: 0,
    });
    sim.play_turn(0);
    sim.play_turn(0);
    sim.disconnect(3);
    sim.advance(TURN_TIMEOUT + 1000);
    assert_eq!(sim.peers[&1].status(3), Some(PlayerStatus::Skipped));
    for _ in 0..4 {
        assert_ne!(sim.active(), Some(3));
        sim.play_turn(0);
    }
    sim.reconnect(3);
    sim.advance(1000);
    assert_eq!(sim.peers[&1].status(3), Some(PlayerStatus::Playing));
    sim.assert_in_sync(&[1, 2, 3]);
}

// --- The log ---------------------------------------------------------------------------

#[test]
fn the_log_replays_and_detects_any_change() {
    let mut sim = Sim::new(3, settings());
    for _ in 0..6 {
        sim.play_turn(0);
    }
    let saved = sim.stores[&2].saved_game().unwrap();
    let rules = Race::default();
    let g = &saved.genesis.record;
    let replayed = Ledger::from_log(&rules, g, &saved.entries, None, false).unwrap();
    assert_eq!(replayed.state_hash(), sim.peers[&2].state_hash());

    let mut edited = saved.entries.clone();
    if let Body::Move(m) = &mut edited[2].proposal.body {
        m.move_data = vec![1];
    }
    assert_eq!(
        Ledger::from_log(&rules, g, &edited, None, false).err(),
        Some(LogError::BadSignature(3))
    );

    let mut edited = saved.entries.clone();
    edited[1].state_hash = [0; 32];
    assert!(matches!(
        Ledger::from_log(&rules, g, &edited, None, false),
        Err(LogError::StateHashMismatch(2))
    ));

    let mut edited = saved.entries.clone();
    edited[3].acks.truncate(1);
    assert_eq!(
        Ledger::from_log(&rules, g, &edited, None, false).err(),
        Some(LogError::NoQuorum(4))
    );

    let mut edited = saved.entries.clone();
    edited.remove(2);
    assert!(Ledger::from_log(&rules, g, &edited, None, false).is_err());

    // Another rule set replays to another state.
    let other = Race { goal: 30, bonus: 1 };
    assert!(matches!(
        Ledger::from_log(&other, g, &saved.entries, None, false),
        Err(LogError::StateHashMismatch(_))
    ));
}

#[test]
fn snapshots_let_a_load_start_part_way() {
    let mut sim = Sim::with_rules(2, settings(), |_| Race {
        goal: i64::MAX,
        bonus: 0,
    });
    for _ in 0..55 {
        sim.play_turn(0);
    }
    let records = sim.stores[&1].records();
    assert!(records
        .iter()
        .any(|r| matches!(r, Record::Snapshot { turn: 50, .. })));
    let saved = sim.stores[&1].saved_game().unwrap();
    let rules = Race {
        goal: i64::MAX,
        bonus: 0,
    };
    let secrets = sim.stores[&1].secrets().unwrap();
    let resumed = Peer::resume(
        rules,
        saved,
        secrets,
        Box::new(MemoryStore::new()),
        PeerConfig::default(),
        sim.now,
    )
    .unwrap();
    assert_eq!(resumed.state_hash(), sim.peers[&1].state_hash());
    assert_eq!(resumed.turn(), 55);
}

#[test]
fn a_crashed_peer_restarts_from_its_files_and_reconnects() {
    let dir = std::env::temp_dir().join(format!(
        "p2p-turn-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut sim = Sim::new(3, settings());
    // Replace player 2's memory store by files.
    let store = FileStore::create(&dir).unwrap();
    let peer = Peer::new(
        Race::default(),
        sim.genesis.clone(),
        sim.secrets[&2].clone(),
        Box::new(store),
        PeerConfig::default(),
        sim.now,
    )
    .unwrap();
    sim.peers.insert(2, peer);
    sim.reconnect(2);
    for _ in 0..4 {
        sim.play_turn(0);
    }
    sim.assert_in_sync(&[1, 2, 3]);

    // Crash: the peer is gone, the others play on.
    sim.disconnect(2);
    sim.peers.remove(&2);
    while sim.peers[&1].turn() < 7 {
        if sim.active() == Some(2) {
            sim.advance(TURN_TIMEOUT + 1000);
        } else {
            sim.play_turn(0);
        }
    }

    let (store, saved, secrets) = FileStore::open(&dir).unwrap();
    assert_eq!(saved.entries.len(), 4);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("secrets.bin"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "only its owner can read the secrets");
    }
    let peer = Peer::resume(
        Race::default(),
        saved,
        secrets,
        Box::new(store),
        PeerConfig::default(),
        sim.now,
    )
    .unwrap();
    assert_eq!(peer.turn(), 4);
    sim.peers.insert(2, peer);
    sim.reconnect(2);
    sim.assert_in_sync(&[1, 2, 3]);
    while sim.active() != Some(2) {
        sim.play_turn(0);
    }
    sim.play_turn(0);
    sim.assert_in_sync(&[1, 2, 3]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_diverged_peer_resyncs_from_genesis() {
    let mut sim = Sim::new(3, settings());
    for _ in 0..3 {
        sim.play_turn(0);
    }
    // Player 3 crashes holding an entry for turn 4 the others never finished.
    sim.disconnect(3);
    let ruling_hash_before = sim.peers[&3].state_hash();
    while sim.peers[&1].turn() < 6 {
        if sim.active() == Some(3) {
            sim.advance(TURN_TIMEOUT + 1000);
        } else {
            sim.play_turn(0);
        }
    }
    assert_eq!(sim.peers[&3].state_hash(), ruling_hash_before);
    sim.reconnect(3);
    sim.assert_in_sync(&[1, 2, 3]);
}

// --- Real TCP ------------------------------------------------------------------------

#[test]
fn three_peers_over_tcp() {
    use std::net::{SocketAddr, TcpListener};
    use std::time::{Duration, Instant};

    use super::net::{NetConfig, NetPeer};

    let free = || -> SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap()
    };
    let secrets: Vec<PlayerSecrets> = (1..=3).map(|p| PlayerSecrets::generate(p, 200)).collect();
    let record = genesis_record(
        &Race::default(),
        secrets.iter().map(|s| s.genesis_player()).collect(),
        None,
        &settings(),
    );
    let mut genesis = SignedGenesis::unsigned(record.clone());
    for s in &secrets {
        genesis
            .add_signature(s.player, record.sign(&s.key))
            .unwrap();
    }
    let addrs: BTreeMap<PlayerId, SocketAddr> = (1..=3).map(|p| (p, free())).collect();
    let nets: Vec<NetPeer<Race>> = secrets
        .iter()
        .map(|s| {
            let peer = Peer::new(
                Race::default(),
                genesis.clone(),
                s.clone(),
                Box::new(MemoryStore::new()),
                PeerConfig::default(),
                0,
            )
            .unwrap();
            let others = addrs
                .iter()
                .filter(|(p, _)| **p != s.player)
                .map(|(p, a)| (*p, *a))
                .collect();
            NetPeer::start(peer, NetConfig::new(addrs[&s.player], others)).unwrap()
        })
        .collect();

    let deadline = Instant::now() + Duration::from_secs(30);
    let wait_until = |f: &dyn Fn() -> bool| {
        while !f() {
            assert!(Instant::now() < deadline, "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait_until(&|| {
        nets.iter()
            .all(|n| n.call(|p, _| p.connected_players().len()).unwrap() == 2)
    });

    for turn in 0..6u64 {
        wait_until(&|| {
            nets.iter()
                .all(|n| n.call(|p, _| p.turn()).unwrap() == turn)
        });
        let active = nets[0].call(|p, _| p.active_player()).unwrap().unwrap();
        let net = &nets[(active - 1) as usize];
        wait_until(&|| net.call(|p, now| p.start_roll(now).is_ok()).unwrap());
        wait_until(&|| {
            net.call(|p, now| p.submit_move(vec![0], now).is_ok())
                .unwrap()
        });
    }
    wait_until(&|| nets.iter().all(|n| n.call(|p, _| p.turn()).unwrap() == 6));
    let hashes: Vec<Hash> = nets
        .iter()
        .map(|n| n.call(|p, _| p.state_hash()).unwrap())
        .collect();
    assert!(hashes.windows(2).all(|w| w[0] == w[1]));
    for n in nets {
        n.shutdown();
    }
}
