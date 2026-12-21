//! Dice rolls from every machine, built on hash chains.
//!
//! Each player commits to all of its future dice contributions at once by
//! publishing the end of a hash chain, its anchor `x_L`:
//!
//! ```text
//! x_i = SHA-256(playerID ‖ x_(i−1))   for i = 1 to L
//! ```
//!
//! A chain covers the global roll indexes `base + 1 ..= base + L`; for roll
//! `k` the player reveals `x_(L − (k − base))`. Anyone can check a link by
//! hashing it forward to the last link they saw, or to the anchor, but nobody
//! can predict it. The first chain has base 0; a renewed chain starts where
//! the last one ends.
//!
//! The links of every participant are combined into one seed per roll:
//!
//! ```text
//! seed  = SHA-256(link_1 ‖ … ‖ link_N ‖ gameID ‖ k)     links by ascending player ID
//! die_j = (uint256(SHA-256(seed ‖ j)) mod sides) + 1
//! ```

use std::collections::BTreeMap;
use std::fmt;

use super::crypto::{random_32, sha256};
use super::{Hash, PlayerId, RollIndex};

/// One step back up a chain: `SHA-256(playerID ‖ link)`.
pub fn chain_step(player: PlayerId, link: &Hash) -> Hash {
    sha256(&[&player.to_be_bytes(), link])
}

/// Applies [`chain_step`] `times` times.
pub fn hash_forward(player: PlayerId, link: &Hash, times: u64) -> Hash {
    let mut h = *link;
    for _ in 0..times {
        h = chain_step(player, &h);
    }
    h
}

/// A player's own hash chain, secret included. Every link is kept: 32 bytes
/// per roll covered.
#[derive(Clone)]
pub struct HashChain {
    player: PlayerId,
    base: RollIndex,
    /// `links[i]` is `x_i`; `links[0]` is the secret, `links[L]` the anchor.
    links: Vec<Hash>,
}

impl HashChain {
    /// A chain from a fresh random secret.
    pub fn generate(player: PlayerId, base: RollIndex, length: u64) -> Self {
        Self::from_secret(player, base, random_32(), length)
    }

    pub fn from_secret(player: PlayerId, base: RollIndex, secret: Hash, length: u64) -> Self {
        let mut links = Vec::with_capacity(length as usize + 1);
        links.push(secret);
        for i in 1..=length as usize {
            let next = chain_step(player, &links[i - 1]);
            links.push(next);
        }
        Self {
            player,
            base,
            links,
        }
    }

    pub fn player(&self) -> PlayerId {
        self.player
    }

    /// The roll index just before the first one this chain covers.
    pub fn base(&self) -> RollIndex {
        self.base
    }

    pub fn length(&self) -> u64 {
        (self.links.len() - 1) as u64
    }

    pub fn secret(&self) -> Hash {
        self.links[0]
    }

    pub fn anchor(&self) -> Hash {
        *self.links.last().expect("a chain has at least its secret")
    }

    pub fn covers(&self, k: RollIndex) -> bool {
        k > self.base && k - self.base <= self.length()
    }

    /// The link to reveal for roll `k`, if this chain covers it.
    pub fn link_for(&self, k: RollIndex) -> Option<Hash> {
        self.covers(k)
            .then(|| self.links[(self.length() - (k - self.base)) as usize])
    }
}

impl fmt::Debug for HashChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HashChain")
            .field("player", &self.player)
            .field("base", &self.base)
            .field("length", &self.length())
            .finish_non_exhaustive()
    }
}

/// Combines the links of every participant of roll `k` into its seed. The
/// links must be ordered by ascending player ID.
pub fn combine_links(links: &[Hash], game_id: &Hash, k: RollIndex) -> Hash {
    let mut parts: Vec<&[u8]> = links.iter().map(|l| l.as_slice()).collect();
    let kb = k.to_be_bytes();
    parts.push(game_id);
    parts.push(&kb);
    sha256(&parts)
}

/// The agreed outcome of one roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    pub index: RollIndex,
    pub seed: Hash,
}

impl Roll {
    /// Die `j` (1, 2, …) of this roll, from 1 to `sides`.
    pub fn die(&self, j: u32, sides: u32) -> u32 {
        assert!(sides > 0, "a die needs at least one side");
        let h = sha256(&[&self.seed, &j.to_be_bytes()]);
        // uint256(h) mod sides, one byte at a time, big-endian.
        let m = sides as u64;
        let r = h.iter().fold(0u64, |acc, &b| (acc * 256 + b as u64) % m);
        r as u32 + 1
    }
}

/// Why a dice link or anchor was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainError {
    UnknownPlayer,
    /// No known chain of this player covers the roll: its new anchor has not
    /// arrived.
    NoChain,
    /// The link does not hash to the last link seen or the anchor.
    BadLink,
    /// A new anchor that does not start where the player's last chain ends.
    AnchorOutOfOrder,
    /// A second, different anchor for the same chain.
    AnchorConflict,
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::UnknownPlayer => "unknown player",
            Self::NoChain => "no anchor covers that roll yet",
            Self::BadLink => "the link does not hash to the player's chain",
            Self::AnchorOutOfOrder => "the new anchor does not follow the current chain",
            Self::AnchorConflict => "a different anchor for that chain is already known",
        };
        f.write_str(s)
    }
}

#[derive(Clone, Debug)]
struct KnownChain {
    base: RollIndex,
    anchor: Hash,
    /// Last revealed link of this chain and its roll index.
    last: Option<(RollIndex, Hash)>,
}

/// The public side of every player's chains: anchors and last revealed links.
#[derive(Clone, Debug)]
pub struct ChainBook {
    length: u64,
    players: BTreeMap<PlayerId, Vec<KnownChain>>,
}

impl ChainBook {
    /// Starts from each player's genesis anchor, covering rolls `1..=length`.
    pub fn new(length: u64, anchors: impl IntoIterator<Item = (PlayerId, Hash)>) -> Self {
        let players = anchors
            .into_iter()
            .map(|(p, anchor)| {
                (
                    p,
                    vec![KnownChain {
                        base: 0,
                        anchor,
                        last: None,
                    }],
                )
            })
            .collect();
        Self { length, players }
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    /// Adds the anchor of a player's next chain, which covers the rolls from
    /// `first_roll_index`. Returns false if it was already known.
    pub fn add_anchor(
        &mut self,
        player: PlayerId,
        first_roll_index: RollIndex,
        anchor: Hash,
    ) -> Result<bool, ChainError> {
        let length = self.length;
        let chains = self
            .players
            .get_mut(&player)
            .ok_or(ChainError::UnknownPlayer)?;
        let base = first_roll_index
            .checked_sub(1)
            .ok_or(ChainError::AnchorOutOfOrder)?;
        if let Some(known) = chains.iter().find(|c| c.base == base) {
            return if known.anchor == anchor {
                Ok(false)
            } else {
                Err(ChainError::AnchorConflict)
            };
        }
        let last = chains.last().expect("every player has a genesis chain");
        if base != last.base + length {
            return Err(ChainError::AnchorOutOfOrder);
        }
        chains.push(KnownChain {
            base,
            anchor,
            last: None,
        });
        Ok(true)
    }

    fn chain(&self, player: PlayerId, k: RollIndex) -> Result<&KnownChain, ChainError> {
        let chains = self.players.get(&player).ok_or(ChainError::UnknownPlayer)?;
        chains
            .iter()
            .find(|c| k > c.base && k - c.base <= self.length)
            .ok_or(ChainError::NoChain)
    }

    /// Whether some known chain of `player` covers roll `k`.
    pub fn covers(&self, player: PlayerId, k: RollIndex) -> bool {
        self.chain(player, k).is_ok()
    }

    /// The last roll index the anchors of `player` cover.
    pub fn covered_until(&self, player: PlayerId) -> RollIndex {
        self.players
            .get(&player)
            .and_then(|c| c.last())
            .map_or(0, |c| c.base + self.length)
    }

    /// Checks that `link` is the genuine link of `player` for roll `k`: it
    /// must hash, `k − k_last` times, to the last link seen of that chain, or
    /// `k − base` times to its anchor. Links of rolls the player missed are
    /// skipped this way.
    pub fn check(&self, player: PlayerId, k: RollIndex, link: &Hash) -> Result<(), ChainError> {
        let c = self.chain(player, k)?;
        let ok = match c.last {
            Some((kl, ll)) if kl < k => hash_forward(player, link, k - kl) == ll,
            Some((kl, ll)) if kl == k => *link == ll,
            _ => hash_forward(player, link, k - c.base) == c.anchor,
        };
        if ok {
            Ok(())
        } else {
            Err(ChainError::BadLink)
        }
    }

    /// Records a checked link as the last one seen.
    pub fn record(&mut self, player: PlayerId, k: RollIndex, link: Hash) {
        let length = self.length;
        if let Some(c) = self
            .players
            .get_mut(&player)
            .and_then(|cs| cs.iter_mut().find(|c| k > c.base && k - c.base <= length))
        {
            if c.last.is_none_or(|(kl, _)| kl < k) {
                c.last = Some((k, link));
            }
        }
    }
}

/// Checks a link against an anchor alone, without any chain book: used to
/// judge cheat proofs.
pub fn link_matches_anchor(
    player: PlayerId,
    base: RollIndex,
    length: u64,
    anchor: &Hash,
    k: RollIndex,
    link: &Hash,
) -> Option<bool> {
    (k > base && k - base <= length).then(|| hash_forward(player, link, k - base) == *anchor)
}
