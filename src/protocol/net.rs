//! TCP transport: runs a [`Peer`] on its own thread, connected to every
//! other player.
//!
//! Each player listens on one address and dials every player with a higher
//! ID, retrying until connected, so each pair shares one connection. Frames
//! are a big-endian `u32` length followed by one encoded signed message. An
//! accepted connection is bound to a player by its first frame, which must be
//! that player's signed HELLO.
//!
//! TCP delivers in order and resends what is lost, so a lost message is never
//! mistaken for a skipped one.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::peer::{Event, Outgoing, Peer};
use super::rules::GameRules;
use super::PlayerId;

/// Largest frame accepted: a full log in a SYNC_RESPONSE fits easily.
const MAX_FRAME: usize = 64 * 1024 * 1024;

/// Where to listen and whom to reach.
#[derive(Clone, Debug)]
pub struct NetConfig {
    pub listen: SocketAddr,
    /// Every other player's listening address.
    pub peers: BTreeMap<PlayerId, SocketAddr>,
    /// How often the peer's timers run.
    pub tick: Duration,
    /// How long to wait between connection attempts.
    pub redial: Duration,
}

impl NetConfig {
    pub fn new(listen: SocketAddr, peers: BTreeMap<PlayerId, SocketAddr>) -> Self {
        Self {
            listen,
            peers,
            tick: Duration::from_millis(200),
            redial: Duration::from_millis(500),
        }
    }
}

type Call<R> = Box<dyn FnOnce(&mut Peer<R>, u64) + Send>;

enum Input<R: GameRules> {
    Connected {
        conn: u64,
        stream: TcpStream,
        player: Option<PlayerId>,
    },
    Frame {
        conn: u64,
        bytes: Vec<u8>,
    },
    Closed {
        conn: u64,
    },
    Call(Call<R>),
    Shutdown,
}

/// A running networked peer.
pub struct NetPeer<R: GameRules> {
    input: Sender<Input<R>>,
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    local_addr: SocketAddr,
}

impl<R> NetPeer<R>
where
    R: GameRules + Send + 'static,
    R::State: Send,
{
    /// Binds the listening address and starts the peer, listener and dialer
    /// threads.
    pub fn start(peer: Peer<R>, config: NetConfig) -> io::Result<Self> {
        let listener = TcpListener::bind(config.listen)?;
        listener.set_nonblocking(true)?;
        let local_addr = listener.local_addr()?;
        let (tx, rx) = mpsc::channel::<Input<R>>();
        let (etx, erx) = mpsc::channel::<Event>();
        let stop = Arc::new(AtomicBool::new(false));
        let connected = Arc::new(Mutex::new(BTreeSet::<PlayerId>::new()));
        let next_conn = Arc::new(Mutex::new(0u64));
        let me = peer.me();
        let mut threads = Vec::new();

        {
            let tx = tx.clone();
            let stop = stop.clone();
            let next_conn = next_conn.clone();
            threads.push(thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let conn = take_id(&next_conn);
                            if stream.set_nonblocking(false).is_ok() {
                                attach(conn, stream, None, &tx);
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(20))
                        }
                        Err(_) => thread::sleep(Duration::from_millis(100)),
                    }
                }
            }));
        }

        {
            let tx = tx.clone();
            let stop = stop.clone();
            let connected = connected.clone();
            let targets: Vec<(PlayerId, SocketAddr)> = config
                .peers
                .iter()
                .filter(|(p, _)| **p > me)
                .map(|(p, a)| (*p, *a))
                .collect();
            let redial = config.redial;
            threads.push(thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    for (p, addr) in &targets {
                        if connected.lock().expect("lock").contains(p) {
                            continue;
                        }
                        if let Ok(stream) = TcpStream::connect_timeout(addr, Duration::from_secs(2))
                        {
                            let conn = take_id(&next_conn);
                            connected.lock().expect("lock").insert(*p);
                            attach(conn, stream, Some(*p), &tx);
                        }
                    }
                    thread::sleep(redial);
                }
            }));
        }

        {
            let stop = stop.clone();
            let tick = config.tick;
            threads.push(thread::spawn(move || {
                run_peer(peer, rx, etx, connected, stop, tick);
            }));
        }

        Ok(Self {
            input: tx,
            events: erx,
            stop,
            threads,
            local_addr,
        })
    }

    /// The address actually listened on (useful with port 0).
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Events from the peer, in order.
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }

    /// Runs `f` on the peer's thread with the current time, and returns its
    /// result: how the front end starts rolls, moves, votes and reads state.
    pub fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Peer<R>, u64) -> T + Send + 'static,
    ) -> Option<T> {
        let (tx, rx) = mpsc::channel();
        let call: Call<R> = Box::new(move |peer, now| {
            let _ = tx.send(f(peer, now));
        });
        self.input.send(Input::Call(call)).ok()?;
        rx.recv().ok()
    }

    /// Stops every thread and closes every connection.
    pub fn shutdown(self) {
        drop(self);
    }
}

impl<R: GameRules> Drop for NetPeer<R> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.input.send(Input::Shutdown);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn take_id(next: &Mutex<u64>) -> u64 {
    let mut n = next.lock().expect("lock");
    *n += 1;
    *n
}

/// Hands a new connection to the peer thread and starts reading from it.
fn attach<R: GameRules + 'static>(
    conn: u64,
    stream: TcpStream,
    player: Option<PlayerId>,
    tx: &Sender<Input<R>>,
) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let Ok(reader) = stream.try_clone() else {
        return;
    };
    if tx
        .send(Input::Connected {
            conn,
            stream,
            player,
        })
        .is_err()
    {
        return;
    }
    let tx = tx.clone();
    thread::spawn(move || read_frames(conn, reader, tx));
}

fn read_frames<R: GameRules + 'static>(conn: u64, mut stream: TcpStream, tx: Sender<Input<R>>) {
    loop {
        let mut len = [0u8; 4];
        if stream.read_exact(&mut len).is_err() {
            break;
        }
        let n = u32::from_be_bytes(len) as usize;
        if n > MAX_FRAME {
            break;
        }
        let mut bytes = vec![0u8; n];
        if stream.read_exact(&mut bytes).is_err() {
            break;
        }
        if tx.send(Input::Frame { conn, bytes }).is_err() {
            return;
        }
    }
    let _ = tx.send(Input::Closed { conn });
}

fn write_frame(stream: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
    let mut framed = Vec::with_capacity(bytes.len() + 4);
    framed.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    framed.extend_from_slice(bytes);
    stream.write_all(&framed)
}

struct Conn {
    stream: TcpStream,
    player: Option<PlayerId>,
}

fn run_peer<R: GameRules>(
    mut peer: Peer<R>,
    rx: Receiver<Input<R>>,
    events: Sender<Event>,
    connected: Arc<Mutex<BTreeSet<PlayerId>>>,
    stop: Arc<AtomicBool>,
    tick: Duration,
) {
    let start = Instant::now();
    let now = || start.elapsed().as_millis() as u64;
    let mut conns: BTreeMap<u64, Conn> = BTreeMap::new();
    let mut by_player: BTreeMap<PlayerId, u64> = BTreeMap::new();
    let mut last_tick = Instant::now();

    let unbind = |conn: u64,
                  conns: &mut BTreeMap<u64, Conn>,
                  by_player: &mut BTreeMap<PlayerId, u64>,
                  peer: &mut Peer<R>,
                  t: u64| {
        if let Some(c) = conns.remove(&conn) {
            let _ = c.stream.shutdown(Shutdown::Both);
            if let Some(p) = c.player {
                if by_player.get(&p) == Some(&conn) {
                    by_player.remove(&p);
                    connected.lock().expect("lock").remove(&p);
                    peer.on_disconnected(p, t);
                }
            }
        }
    };

    while !stop.load(Ordering::Relaxed) {
        let wait = tick.saturating_sub(last_tick.elapsed());
        match rx.recv_timeout(wait) {
            Ok(Input::Shutdown) => break,
            Ok(Input::Call(f)) => f(&mut peer, now()),
            Ok(Input::Connected {
                conn,
                stream,
                player,
            }) => {
                conns.insert(conn, Conn { stream, player });
                if let Some(p) = player {
                    if let Some(old) = by_player.insert(p, conn) {
                        if let Some(c) = conns.remove(&old) {
                            let _ = c.stream.shutdown(Shutdown::Both);
                        }
                    }
                    connected.lock().expect("lock").insert(p);
                    peer.on_connected(p, now());
                }
            }
            Ok(Input::Frame { conn, bytes }) => {
                let bound = conns.get(&conn).map(|c| c.player);
                match bound {
                    Some(Some(p)) => peer.on_bytes(p, &bytes, now()),
                    Some(None) => match peer.identify(&bytes) {
                        Some(p) => {
                            if let Some(old) = by_player.insert(p, conn) {
                                if old != conn {
                                    if let Some(c) = conns.remove(&old) {
                                        let _ = c.stream.shutdown(Shutdown::Both);
                                    }
                                }
                            }
                            if let Some(c) = conns.get_mut(&conn) {
                                c.player = Some(p);
                            }
                            connected.lock().expect("lock").insert(p);
                            peer.on_connected(p, now());
                            peer.on_bytes(p, &bytes, now());
                        }
                        None => {
                            if let Some(c) = conns.remove(&conn) {
                                let _ = c.stream.shutdown(Shutdown::Both);
                            }
                        }
                    },
                    None => {}
                }
            }
            Ok(Input::Closed { conn }) => {
                let t = now();
                unbind(conn, &mut conns, &mut by_player, &mut peer, t);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if last_tick.elapsed() >= tick {
            peer.tick(now());
            last_tick = Instant::now();
        }
        // Sending can fail and disconnect, which can produce more to send.
        for _ in 0..8 {
            let out = peer.take_outgoing();
            if out.is_empty() {
                break;
            }
            let mut failed = Vec::new();
            for o in out {
                match o {
                    Outgoing::Send { to, bytes } => {
                        if let Some(conn) = by_player.get(&to).copied() {
                            if let Some(c) = conns.get_mut(&conn) {
                                if write_frame(&mut c.stream, &bytes).is_err() {
                                    failed.push(conn);
                                }
                            }
                        }
                    }
                    Outgoing::Disconnect(p) => {
                        if let Some(conn) = by_player.get(&p).copied() {
                            failed.push(conn);
                        }
                    }
                }
            }
            let t = now();
            for conn in failed {
                unbind(conn, &mut conns, &mut by_player, &mut peer, t);
            }
        }
        for e in peer.take_events() {
            let _ = events.send(e);
        }
    }
    for (_, c) in conns {
        let _ = c.stream.shutdown(Shutdown::Both);
    }
}
