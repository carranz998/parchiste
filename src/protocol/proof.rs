//! Cheat proofs that anyone can check from the signed messages alone.
//!
//! A peer never trusts a reporter: it checks the proof itself. This module
//! makes the checks that need nothing but the genesis record. Proofs that
//! depend on the state at some turn (a move out of turn, an illegal move) or
//! on a clock (a withheld reveal) get their remaining checks from the peer.

use super::dice::link_matches_anchor;
use super::genesis::GenesisRecord;
use super::message::{CheatProof, SignedMessage};
use super::{Hash, PlayerId};

fn signed_by(m: &SignedMessage, genesis: &GenesisRecord, game_id: &Hash, who: PlayerId) -> bool {
    m.from == who && m.body.game_id() == game_id && m.verify(genesis)
}

/// Checks everything about `proof` that the signed messages and the genesis
/// record alone can show.
pub fn verify_static(
    genesis: &GenesisRecord,
    game_id: &Hash,
    accused: PlayerId,
    proof: &CheatProof,
) -> Result<(), &'static str> {
    let signed = |m: &SignedMessage| signed_by(m, genesis, game_id, accused);
    match proof {
        CheatProof::Equivocation { a, b } => {
            if !signed(a) || !signed(b) {
                return Err("the messages are not both signed by the accused");
            }
            if a.slot().is_none() || a.slot() != b.slot() {
                return Err("the messages are not for the same turn or roll");
            }
            if a.body == b.body {
                return Err("the messages say the same thing");
            }
            Ok(())
        }
        CheatProof::OutOfTurn { mv } | CheatProof::IllegalMove { mv, .. } => {
            if !signed(mv) || mv.as_move().is_none() {
                return Err("not a MOVE signed by the accused");
            }
            Ok(())
        }
        CheatProof::OmittedRoll { mv, roll } => {
            let (Some(m), Some(r)) = (mv.as_move(), roll.as_roll()) else {
                return Err("not a MOVE and a ROLL");
            };
            if !signed(mv) || !signed(roll) {
                return Err("not signed by the accused");
            }
            if r.turn != m.turn || m.roll_indexes.contains(&r.roll_index) {
                return Err("the move does not leave that roll out");
            }
            Ok(())
        }
        CheatProof::BadLink { reveal, anchor } => {
            let Some(rv) = reveal.as_reveal() else {
                return Err("not a DICE_REVEAL");
            };
            if !signed(reveal) {
                return Err("not signed by the accused");
            }
            let (base, anchor_hash) = match anchor {
                None => (
                    0,
                    genesis
                        .player(accused)
                        .ok_or("unknown player")?
                        .chain_anchor,
                ),
                Some(a) => {
                    let Some(na) = a.as_anchor() else {
                        return Err("not a NEW_ANCHOR");
                    };
                    if !signed(a) {
                        return Err("anchor not signed by the accused");
                    }
                    (na.first_roll_index.saturating_sub(1), na.anchor)
                }
            };
            match link_matches_anchor(
                accused,
                base,
                genesis.chain_length,
                &anchor_hash,
                rv.roll_index,
                &rv.link,
            ) {
                Some(false) => Ok(()),
                Some(true) => Err("the link is genuine"),
                None => Err("that chain does not cover the roll"),
            }
        }
        CheatProof::BadRoll { roll } => {
            let Some(r) = roll.as_roll() else {
                return Err("not a ROLL");
            };
            if !signed(roll) {
                return Err("not signed by the accused");
            }
            if roll_is_malformed(genesis, accused, &r.participants) {
                Ok(())
            } else {
                Err("the roll is well formed")
            }
        }
        CheatProof::WithheldReveal { roll } => {
            let Some(r) = roll.as_roll() else {
                return Err("not a ROLL");
            };
            if roll.body.game_id() != game_id || !roll.verify(genesis) {
                return Err("the ROLL is not validly signed");
            }
            if !r.participants.contains(&accused) {
                return Err("the ROLL does not list the accused");
            }
            Ok(())
        }
    }
}

/// A ROLL anyone can see is wrong: fewer than two participants, not sorted
/// and unique, an unknown player, or a roller that does not take part.
pub fn roll_is_malformed(
    genesis: &GenesisRecord,
    roller: PlayerId,
    participants: &[PlayerId],
) -> bool {
    participants.len() < 2
        || participants.windows(2).any(|w| w[0] >= w[1])
        || participants.iter().any(|p| genesis.player(*p).is_none())
        || !participants.contains(&roller)
}

/// A short description of what a proof shows.
pub fn proof_name(proof: &CheatProof) -> &'static str {
    match proof {
        CheatProof::Equivocation { .. } => "two different signed messages for the same slot",
        CheatProof::OutOfTurn { .. } => "move out of turn",
        CheatProof::IllegalMove { .. } => "illegal move",
        CheatProof::OmittedRoll { .. } => "move leaving out a roll",
        CheatProof::BadLink { .. } => "fake dice link",
        CheatProof::BadRoll { .. } => "malformed roll",
        CheatProof::WithheldReveal { .. } => "withheld dice reveal",
    }
}
