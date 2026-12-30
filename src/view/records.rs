//! What the apps get: plain records with everything ready to show. They reach
//! Kotlin and Python as they are, so the apps know no rules.

#[cfg(doc)]
use crate::api::{all_tags, search_abilities, Game};

/// A pawn, at home or on the board, in the units of [`BoardSvg`](crate::BoardSvg)'s size
/// and measured from the drawing's top-left corner.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PawnView {
    /// What [`Game::click_pawn`] takes.
    pub id: u32,
    /// Centre of the pawn.
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// Its owner's colour, as #rrggbb.
    pub color: String,
    /// Shown on the pawn, from 1. No other pawn of the same colour has it, even
    /// when there are so many players that some share a colour.
    pub number: u32,
    /// A colour that can be read on `color`, for the number, as #rrggbb.
    pub number_color: String,
    /// Points banked on it.
    pub points: u32,
    /// true for the pawn that carries its team's key.
    pub has_key: bool,
    /// true while the last roll, or a bonus, can be spent on this pawn.
    pub movable: bool,
    /// true while a click on this pawn does something.
    pub selectable: bool,
    /// true for the pawn clicked last, until something is done or the turn ends.
    pub selected: bool,
    /// Its abilities, by [`AbilityInfo::name`]. Empty if it has none.
    pub abilities: Vec<String>,
}

/// An ability a pawn can have, as the players read it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AbilityInfo {
    /// What identifies it, and what [`Game::pick_ability`] takes.
    pub name: String,
    /// The part of the rules it changes.
    pub group: String,
    pub effect: String,
    /// Its limits and costs, or empty.
    pub nerf: String,
    /// What [`search_abilities`] finds it by, from [`all_tags`].
    pub tags: Vec<String>,
}

/// Tags that answer the same question about an ability.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TagGroup {
    pub name: String,
    pub tags: Vec<String>,
}

/// A pawn waiting for an ability.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DraftPawn {
    /// What [`Game::pick_ability`] takes, from 0.
    pub index: u32,
    /// The number shown on it.
    pub number: u32,
    /// [`AbilityInfo::name`], once it has one.
    pub ability: Option<String>,
}

/// An ability has to be picked, before the match or later. Until it is, nothing
/// else can be done.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DraftView {
    /// Who picks, from 1, and their colour.
    pub player: u32,
    pub color: String,
    /// What to do.
    pub text: String,
    /// Their pawns, or none if the ability is not for a pawn to choose.
    pub pawns: Vec<DraftPawn>,
    /// The abilities that cannot be picked, by [`AbilityInfo::name`].
    pub taken: Vec<String>,
    /// true if the picked ability can replace the one of a pawn, or be left
    /// with [`Game::skip_pick`].
    pub can_skip: bool,
    /// true if [`Game::undo_pick`] can take back the last pick.
    pub can_undo: bool,
    /// true once the match has started: the pick answers a question.
    pub in_match: bool,
}

/// A marker on a square of the track.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TokenView {
    /// Centre of the square.
    pub x: f32,
    pub y: f32,
    /// Side of the square.
    pub size: f32,
    /// The colour of who put it there, as #rrggbb.
    pub color: String,
    /// The ability it comes from.
    pub label: String,
}

/// A square to choose by clicking on it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SquareView {
    /// What [`Game::act`] takes.
    pub id: String,
    /// Top-left corner of the square.
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// The square where the selected pawn would land, in the units of [`PawnView`].
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TargetView {
    /// Top-left corner of the square.
    pub x: f32,
    pub y: f32,
    /// Side of the square.
    pub size: f32,
    /// The pawn's colour, as #rrggbb.
    pub color: String,
}

/// A point of the drawing, in the units of [`PawnView`].
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PathPoint {
    pub x: f32,
    pub y: f32,
}

/// How a pawn got to another place, to animate it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PawnMove {
    /// The [`PawnView::id`] of the pawn. One pawn can have several moves.
    pub id: u32,
    /// How long after the action it starts. Until then, the pawn is at the
    /// first point of its first move.
    pub delay_ms: u32,
    /// The points it hops through, from where it was to where it goes: at least
    /// two.
    pub path: Vec<PathPoint>,
    /// How long this move lasts; every hop takes the same time.
    pub duration_ms: u32,
}

/// Something the player can do besides clicking pawns, to show as a button.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionView {
    /// What [`Game::act`] takes.
    pub id: String,
    /// What to write on the button.
    pub label: String,
}

/// Everything about a game that changes, ready to show.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct GameView {
    /// Every pawn, by [`PawnView::id`].
    pub pawns: Vec<PawnView>,
    /// The pawns moved by the action that returned this view, one after another.
    pub moves: Vec<PawnMove>,
    /// What can be done now: with the selected pawn, and between pawns that
    /// share a square.
    pub actions: Vec<ActionView>,
    /// Where the last roll, or a bonus, takes the selected pawn, while it waits to move.
    pub target: Option<TargetView>,
    /// The markers of the abilities.
    pub tokens: Vec<TokenView>,
    /// The squares to choose from, when a question is about squares.
    pub squares: Vec<SquareView>,
    /// The ability to pick now. While there is one, the apps show the screen to
    /// pick it instead of the board.
    pub draft: Option<DraftView>,
    /// The colour of the player who has to do something: the one whose turn it
    /// is, one who is asked something, or the winner once the game is over, as
    /// #rrggbb. When a turn starts and the dice is about to roll by itself, it
    /// is still that of the last player, so that it changes with the roll.
    pub turn_color: String,
    /// The last roll, or `None` before the first and while a player has
    /// something to do before their own.
    pub roll: Option<u32>,
    /// The same two while the pawns in `moves` are on their way: who moved them.
    pub moving_color: String,
    pub moving_roll: Option<u32>,
    /// true when the apps have to call [`Game::go_on`], `delay_ms` after showing
    /// this view and the moves in it: to roll, or for an automatic player to do
    /// something. false while a player has to choose, once the game is over, and
    /// if no roll can ever bring a pawn out.
    pub goes_on: bool,
    /// How long to wait before that: enough to see what happened.
    pub delay_ms: u32,
    /// What the player has to do, or who won, in a few words. Empty when there
    /// is nothing to do or an automatic player does it.
    pub message: String,
}

/// A variable of the match that is decided before it and never changes.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MatchVariable {
    pub name: String,
    pub value: String,
}

/// What the next key costs a team now.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TeamKeyPrice {
    /// The team, from 1, and its colour, as #rrggbb.
    pub player: u32,
    pub color: String,
    /// One price, or one for each pawn if their abilities make them different.
    pub price: String,
}

/// The variables of a match, for the players to check.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MatchInfo {
    /// The points that make a key on this board, without abilities.
    pub key_price: u32,
    pub variables: Vec<MatchVariable>,
    pub teams: Vec<TeamKeyPrice>,
}
