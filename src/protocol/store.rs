//! Saves: the signed log on disk, and the player's secrets beside it.
//!
//! The log file is append-only: a magic header, then records of
//! `[tag u8][length u32][payload]`. A peer writes each entry before it sends
//! the entry's ACK, and again once the turn completes with every ACK; a later
//! entry for a turn replaces that turn and everything after it. A record cut
//! short by a crash is ignored on load.
//!
//! The secrets file holds the signing key and every dice-chain secret. It is
//! readable only by its owner: without it a restarted peer can neither sign
//! nor reveal.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::codec::{Canonical, DecodeError, DecodeResult, Decoder, Encoder};
use super::genesis::{PlayerSecrets, SignedGenesis};
use super::{LogEntry, RollIndex, Turn};

const LOG_MAGIC: &[u8; 8] = b"P2PTLOG1";
const LOG_FILE: &str = "game.log";
const SECRETS_FILE: &str = "secrets.bin";

/// One record of the log file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Record {
    Genesis(SignedGenesis),
    /// Turn `entry.turn`, replacing any entry for it or a later turn.
    Entry(LogEntry),
    /// The full state after `turn`, in canonical bytes, and the rolls carried
    /// into the next turn.
    Snapshot {
        turn: Turn,
        state: Vec<u8>,
        carried: Vec<RollIndex>,
    },
}

impl Canonical for Record {
    fn encode(&self, e: &mut Encoder) {
        match self {
            Self::Genesis(g) => {
                e.u8(1);
                g.encode(e);
            }
            Self::Entry(x) => {
                e.u8(2);
                x.encode(e);
            }
            Self::Snapshot {
                turn,
                state,
                carried,
            } => {
                e.u8(3).u64(*turn).bytes(state);
                e.list(carried, |e, k| {
                    e.u64(*k);
                });
            }
        }
    }

    fn decode(d: &mut Decoder) -> DecodeResult<Self> {
        Ok(match d.u8()? {
            1 => Self::Genesis(SignedGenesis::decode(d)?),
            2 => Self::Entry(LogEntry::decode(d)?),
            3 => Self::Snapshot {
                turn: d.u64()?,
                state: d.bytes()?,
                carried: d.list(|d| d.u64())?,
            },
            _ => return Err(DecodeError("unknown record")),
        })
    }
}

/// Where a peer keeps its log and secrets.
pub trait LogStore: Send {
    /// Appends a record and makes sure it reached the disk.
    fn append(&mut self, record: &Record) -> io::Result<()>;
    /// Replaces the saved secrets.
    fn save_secrets(&mut self, secrets: &PlayerSecrets) -> io::Result<()>;
}

/// A game as saved: the genesis record, the log with every replacement
/// applied, and the snapshots that still match it.
#[derive(Clone, Debug)]
pub struct SavedGame {
    pub genesis: SignedGenesis,
    pub entries: Vec<LogEntry>,
    /// `(turn, state bytes, carried rolls)`, oldest first.
    pub snapshots: Vec<(Turn, Vec<u8>, Vec<RollIndex>)>,
}

impl SavedGame {
    /// Folds the records of a log, in order.
    pub fn from_records(records: &[Record]) -> Result<Self, DecodeError> {
        let mut genesis = None;
        let mut entries: Vec<LogEntry> = Vec::new();
        let mut snapshots: Vec<(Turn, Vec<u8>, Vec<RollIndex>)> = Vec::new();
        for r in records {
            match r {
                Record::Genesis(g) => genesis = Some(g.clone()),
                Record::Entry(e) => {
                    if e.turn == 0 || e.turn > entries.len() as Turn + 1 {
                        return Err(DecodeError("log entry out of order"));
                    }
                    entries.truncate(e.turn as usize - 1);
                    snapshots.retain(|(t, _, _)| *t < e.turn);
                    entries.push(e.clone());
                }
                Record::Snapshot {
                    turn,
                    state,
                    carried,
                } => snapshots.push((*turn, state.clone(), carried.clone())),
            }
        }
        Ok(Self {
            genesis: genesis.ok_or(DecodeError("the log has no genesis record"))?,
            entries,
            snapshots,
        })
    }
}

/// A store in memory, for tests and for games nobody needs to resume.
/// Clones share the same records.
#[derive(Clone, Default)]
pub struct MemoryStore {
    inner: Arc<Mutex<MemoryInner>>,
}

#[derive(Default)]
struct MemoryInner {
    records: Vec<Record>,
    secrets: Option<Vec<u8>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn records(&self) -> Vec<Record> {
        self.inner.lock().expect("store lock").records.clone()
    }

    pub fn secrets(&self) -> Option<PlayerSecrets> {
        let inner = self.inner.lock().expect("store lock");
        inner
            .secrets
            .as_ref()
            .and_then(|b| PlayerSecrets::from_bytes(b).ok())
    }

    pub fn saved_game(&self) -> Result<SavedGame, DecodeError> {
        SavedGame::from_records(&self.records())
    }
}

impl LogStore for MemoryStore {
    fn append(&mut self, record: &Record) -> io::Result<()> {
        self.inner
            .lock()
            .expect("store lock")
            .records
            .push(record.clone());
        Ok(())
    }

    fn save_secrets(&mut self, secrets: &PlayerSecrets) -> io::Result<()> {
        self.inner.lock().expect("store lock").secrets = Some(secrets.to_bytes());
        Ok(())
    }
}

/// A game saved in a folder: `game.log` and `secrets.bin`.
pub struct FileStore {
    dir: PathBuf,
    log: File,
}

impl FileStore {
    /// Creates the folder's files for a new game. Fails if a log is already
    /// there, so a saved game is never overwritten.
    pub fn create(dir: impl AsRef<Path>) -> io::Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        let mut log = OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(dir.join(LOG_FILE))?;
        log.write_all(LOG_MAGIC)?;
        log.sync_data()?;
        Ok(Self { dir, log })
    }

    /// Opens a saved game: its records and its secrets.
    pub fn open(dir: impl AsRef<Path>) -> io::Result<(Self, SavedGame, PlayerSecrets)> {
        let dir = dir.as_ref().to_path_buf();
        let path = dir.join(LOG_FILE);
        let mut bytes = Vec::new();
        File::open(&path)?.read_to_end(&mut bytes)?;
        if bytes.len() < LOG_MAGIC.len() || &bytes[..LOG_MAGIC.len()] != LOG_MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not a game log"));
        }
        let mut records = Vec::new();
        let mut pos = LOG_MAGIC.len();
        let mut valid_len = pos;
        while bytes.len() - pos >= 5 {
            let len =
                u32::from_be_bytes(bytes[pos + 1..pos + 5].try_into().expect("4 bytes")) as usize;
            let end = pos + 5 + len;
            if end > bytes.len() {
                break; // cut short by a crash
            }
            let mut framed = Vec::with_capacity(len + 1);
            framed.push(bytes[pos]);
            framed.extend_from_slice(&bytes[pos + 5..end]);
            match Record::from_bytes(&framed) {
                Ok(r) => records.push(r),
                Err(_) => break,
            }
            pos = end;
            valid_len = end;
        }
        let saved = SavedGame::from_records(&records)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let secrets_bytes = fs::read(dir.join(SECRETS_FILE))?;
        let secrets = PlayerSecrets::from_bytes(&secrets_bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let log = OpenOptions::new().append(true).open(&path)?;
        // Drop a record cut short, so new records follow the last whole one.
        log.set_len(valid_len as u64)?;
        Ok((Self { dir, log }, saved, secrets))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl LogStore for FileStore {
    fn append(&mut self, record: &Record) -> io::Result<()> {
        let body = record.to_bytes();
        let (tag, payload) = body.split_first().expect("a record has a tag");
        let mut framed = Vec::with_capacity(body.len() + 4);
        framed.push(*tag);
        framed.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        framed.extend_from_slice(payload);
        self.log.write_all(&framed)?;
        self.log.sync_data()
    }

    fn save_secrets(&mut self, secrets: &PlayerSecrets) -> io::Result<()> {
        let tmp = self.dir.join(format!("{SECRETS_FILE}.tmp"));
        let mut opts = OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(&secrets.to_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, self.dir.join(SECRETS_FILE))?;
        Ok(())
    }
}
