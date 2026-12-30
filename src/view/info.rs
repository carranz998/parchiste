//! The variables of a match, and what the key costs.

use crate::board::Board;
use crate::config::BoardConfig;
use crate::rules::Match;

use super::records::{MatchInfo, MatchVariable, TeamKeyPrice};

/// The variables of the match, and what the key costs each team now.
pub fn info_of(config: &BoardConfig, dice_sides: u32, state: &Match) -> MatchInfo {
    MatchInfo {
        key_price: state.key_points(),
        variables: variables_of(config, dice_sides, state),
        teams: (0..state.pawns.len())
            .map(|player| TeamKeyPrice {
                player: player as u32 + 1,
                color: Board::player_color(player).into(),
                price: key_price_of(state, player),
            })
            .collect(),
    }
}

/// What was chosen on the start screen, with its names, and what comes from it.
fn variables_of(config: &BoardConfig, dice_sides: u32, state: &Match) -> Vec<MatchVariable> {
    let entry = config.track_length - 1;
    let start = match config.start_offset.unwrap_or(entry) {
        start if start == entry => format!("{start} (entry)"),
        start => start.to_string(),
    };
    let gaps: Vec<String> = config.safe_gap_pattern.iter().map(u32::to_string).collect();
    let goal_is_cell = if config.goal_is_cell { "yes" } else { "no" };
    [
        ("Players", config.player_count.to_string()),
        ("Pawns per team", config.pawn_count.to_string()),
        ("Dice sides", dice_sides.to_string()),
        ("Track length", config.track_length.to_string()),
        ("Hallway length", config.hallway_length.to_string()),
        ("Start offset", start),
        ("Safe gaps", gaps.join(", ")),
        ("Goal is cell", goal_is_cell.into()),
        (
            "Steps from start to goal",
            state.board.trip_length().to_string(),
        ),
    ]
    .map(|(name, value)| MatchVariable {
        name: name.into(),
        value,
    })
    .into()
}

/// What the next key costs a team: one number if it is the same for every pawn.
fn key_price_of(state: &Match, player: usize) -> String {
    let costs: Vec<u32> = (0..state.pawn_count())
        .map(|pawn| state.key_cost((player, pawn)))
        .collect();
    if costs.iter().all(|cost| *cost == costs[0]) {
        return costs[0].to_string();
    }
    let each = costs.iter().enumerate();
    let each = each.map(|(pawn, cost)| format!("pawn {}: {cost}", state.number(player, pawn)));
    each.collect::<Vec<_>>().join(", ")
}
