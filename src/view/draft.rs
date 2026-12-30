//! The screen where an ability is picked.

use crate::board::Board;
use crate::rules::{catalog, AbilityRef, Match, Stage};

use super::records::{DraftPawn, DraftView};

/// The ability to pick, in the draft or because one lets a player do it.
pub fn draft_of(state: &Match) -> Option<DraftView> {
    let all = catalog::all();
    if let Some(ask) = state.asking() {
        let offered: std::collections::BTreeSet<AbilityRef> =
            ask.choices.iter().filter_map(|c| c.ability).collect();
        return (!offered.is_empty()).then(|| DraftView {
            player: ask.player as u32 + 1,
            color: Board::player_color(ask.player).into(),
            text: ask.text.clone(),
            pawns: Vec::new(),
            taken: all
                .filter(|ability| !offered.contains(ability))
                .map(|ability| ability.name.to_string())
                .collect(),
            can_skip: false,
            can_undo: false,
            in_match: true,
        });
    }
    if state.stage != Stage::Draft {
        return None;
    }
    let player = state.draft.player();
    let can_skip = state.is_spare_pick();
    let text = if state.draft.is_banning() {
        "ban one ability: nobody can pick it"
    } else if can_skip {
        "pick one more ability to replace another, or leave it"
    } else {
        "pick an ability for one of your pawns"
    };
    let pawns = (0..state.pawn_count()).map(|pawn| DraftPawn {
        index: pawn as u32,
        number: state.number(player, pawn) as u32,
        ability: state
            .kit((player, pawn))
            .first()
            .map(|ability| ability.name.to_string()),
    });
    Some(DraftView {
        player: player as u32 + 1,
        color: Board::player_color(player).into(),
        text: format!("Player {}, {text}", player + 1),
        pawns: if state.draft.is_banning() {
            Vec::new()
        } else {
            pawns.collect()
        },
        taken: state
            .draft
            .taken()
            .map(|ability| ability.name.to_string())
            .collect(),
        can_skip,
        can_undo: state.can_undo_pick(),
        in_match: false,
    })
}
