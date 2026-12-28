//! What each ability changes in the match.
//!
//! An ability is made of parts, all of them data, in [`ABILITIES`]:
//!
//! - its [`Change`]s, which alter a [`Rule`] for as long as it works: by how
//!   much, how far away and in which circumstances ([`When`]);
//! - its [`Power`], if the player starts it: what it costs, whom it can be used
//!   on and what it does ([`Deed`]);
//! - its [`Marker`], if it leaves one on the board.
//!
//! The rest of the rules never ask for an ability: they ask who has a change of
//! the rule they apply (see [`super::query`]), whatever ability it comes from.
//! So a new ability made of parts there already are only needs a line here.

use super::{AGAIN_ROLL, SPAWN_ROLL};

/// Any distance.
pub const ANY: usize = usize::MAX;

/// A rule of the match that abilities can change. `n` and `reach` are the ones
/// of the [`Change`]; `reach` is in squares unless it says otherwise. "It" is
/// the pawn with the ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rule {
    // Coming out.
    /// A 5 never forces it out, and gives another roll while it is at home.
    ExtraRollOnFive,
    /// A 5 forces nobody out while it is on the track.
    FreeFive,
    /// It comes out on any roll from `n` to 6.
    ExitOn,
    /// Its first move after coming out thanks to this ability counts half.
    HalfFirstMove,
    /// A roll of its own, after one that is not a 5, brings it out from `n`.
    ExitRoll,
    /// It can come out on a safe square up to `reach` past its start.
    ExitToSafe,
    /// Its team can come out onto its square.
    ExitHere,
    /// Its team can come out onto its square, up to `reach` past the start.
    ExitHereWithin,
    /// Its team can come out onto the first safe square past the start.
    ExitToFirstSafe,
    /// The rest of the team comes out with it on a 5.
    ExitTogether,
    /// It can capture a lone foe up to `reach` ahead when it comes out.
    ExitAmbush,
    /// It can swap places with any pawn when it comes out.
    ExitSwap,
    /// It gets `n` points when it comes out.
    ExitPoints,
    /// It may move `n` when a pawn of its team comes out.
    ExitMovesIt,
    /// A pawn of its team may move `n` when it comes out.
    ExitMovesPawn,
    /// Its ability is picked when it comes out.
    PickOnExit,
    /// A pawn of its team comes out when the turn starts.
    ExitEachTurn,
    /// The next turn after an ally is captured, it comes out on any roll.
    FreeCaptured,

    // How far a pawn moves.
    /// Its moves are `n` longer.
    Stride,
    /// Its moves are `n` longer, but then do not capture.
    QuietStride,
    /// Its moves are twice as long, but do not capture.
    DoubleStride,
    /// Its moves are at most `n` long.
    StrideCap,
    /// Its bonus moves are `n` longer.
    BonusStride,
    /// The moves of allies from its square are `n` longer.
    StrideFromHere,
    /// Its carrier's moves are `n` longer within `reach`, but do not capture.
    CarrierStride,
    /// Each pawn of its formation moves `n` more, within `reach`, but does not
    /// capture.
    FormationStride,
    /// A foe carrier moves `n` less while it is within `reach` of its gate.
    GateDrag,
    /// Its move is `n` longer when it goes past a safe square.
    StrideOverSafe,
    /// Squares with allies do not count.
    SkipAllies,

    // Other ways to use a roll to move.
    /// It can move `n` more or less, without capturing.
    TuneRoll,
    /// It can move `n` more or less, to capture without a bonus.
    TuneCapture,
    /// Its team's bonus moves can be `n` longer or shorter, without capturing.
    TuneBonus,
    /// It can move back, without capturing.
    MoveBack,
    /// It can move back to capture.
    CaptureBack,
    /// A roll of `n` can take it to the next safe square.
    HopToSafe,
    /// It can stop anywhere on its way.
    StopEarly,
    /// It can stop at its gate.
    StopAtGate,
    /// Loaded allies can stop on its square.
    StopLoadedHere,
    /// Allies can stop on its square.
    StopHere,
    /// A 6 can move it `n`.
    SixAs,
    /// A 6 used as that gives no other roll.
    SixAsEndsRolls,
    /// Any roll can move it `n`.
    RollAs,
    /// It can capture a lone foe it goes past.
    CapturePast,
    /// It can enter the hallway from the squares next to the gate.
    SideGate,
    /// It can turn round at the gate, without capturing.
    TurnAtGate,
    /// It goes back the steps it has left over at the goal.
    BounceAtGoal,
    /// Its team does not need the exact roll for the goal.
    OvershootGoal,

    // What stops a pawn.
    /// Barriers do not stop it.
    PassBarriers,
    /// It can go past a barrier.
    PassBarrierOnce,
    /// Foe barriers within `reach` do not stop its team.
    OpenBarriers,
    /// Foes can go past its barrier if they give it `n` points.
    BarrierToll,
    /// It can stop before a foe barrier, and moves one of its pawns `n`.
    RamBarrier,
    /// With an ally on the next square, both squares are blocked.
    LongBarrier,
    /// Three in a row stop foes.
    LineBlocks,
    /// Foe moves of up to `n` cannot go past it.
    BlockShortMoves,
    /// The first foe past it each turn stops on the next square.
    StopFirstPast,
    /// Foes stop on the squares next to it.
    StopBeside,
    /// Foes on its safe square need at least `n` to leave.
    HoldOnSafe,
    /// Foes within `reach` cannot use bonuses.
    BanBonus,
    /// Foes cannot stop on its square, if it is safe and nobody's start.
    BanStopOnSafe,
    /// Foes cannot stop at its team's gate.
    BanStopAtGate,
    /// Loaded foes cannot stop within `reach`.
    BanLoadedStop,
    /// Foes cannot stop next to it.
    BanStopBeside,
    /// An ally it leaves in a barrier still blocks.
    LeaveWall,

    // What comes of a move.
    /// An ally on its square can ride along.
    Ferry,
    /// It can take the square an ally next to it leaves.
    FillGap,
    /// An ally it leaves behind on the next square may move `n`.
    MoveLeftAlly,
    /// It may move as much as its carrier.
    FollowCarrier,
    /// It and the partner picked at the start may move `n` with each other.
    Partner,
    /// If it is first, the last one may move `n`.
    MoveLast,
    /// It can roll for `n` more, again and again.
    PushLuck,
    /// An ally that goes past it, or that it goes past, may move `n`.
    MovePassedAlly,
    /// Allies that go past it cannot be captured.
    ShieldPassing,
    /// It and the allies it meets on the way can give each other points.
    DonatePassing,
    /// It can give the key to an ally it goes past.
    HandKeyPassing,
    /// Whoever uses its team's bonuses cannot be captured.
    ShieldBonusMover,
    /// It rolls again when it stops on a safe square.
    RollOnSafe,
    /// An ally may move `n` when it stops on a safe square.
    MoveAllyOnSafe,
    /// It may move `n` onto a safe square.
    StepToSafe,
    /// An ally within `reach` can join it.
    AttractAlly,
    /// Allies that stop within `reach` can go onto its square.
    SlideHere,
    /// Its team rolls again when two of its pawns meet.
    RollOnMeeting,
    /// A foe between it and an ally moves `n` back.
    Squeeze,
    /// A foe between it and an ally goes home when it stops.
    Pincer,
    /// Its team captures foes next to it from one square short.
    Spotter,
    /// Its team captures the foe it marks each turn from one square away.
    MarkPrey,
    /// It captures a lone foe that stops just ahead.
    Ambush,
    /// A loaded foe that stops next to it goes home.
    LoadedTrap,
    /// It may move `n` after a turn in which a foe stops up to `reach` behind.
    StepWhenChased,

    // Capturing.
    /// It captures on safe squares, without a bonus.
    CaptureOnSafe,
    /// Foes within `reach` can be captured on safe squares, without a bonus.
    ExposeFoes,
    /// It can capture its captor on any square.
    Grudge,
    /// It gets up to `n` of the points of who it captures.
    StealPoints,
    /// It may move `n` when an ally captures.
    MoveOnCapture,
    /// Its captures give a bonus of `n`.
    CaptureBonus,
    /// Capturing the foe picked at the start gives a bonus of `n`.
    NemesisBonus,
    /// Foes that capture its team get a bonus of `n`.
    FoeCaptureBonus,
    /// It chooses who uses the bonus of a foe's capture.
    PickBonusUser,
    /// A die is added to its team's bonuses.
    BonusDie,
    /// It gets `n` points for each bonus of its team.
    BonusPoints,
    /// It gives another roll at the end of a turn in which it captured.
    CaptureRoll,

    // Being captured.
    /// It cannot be captured.
    Guard,
    /// It cannot be captured with moves of up to `n`.
    GuardFromSteps,
    /// It cannot be captured with rolls below `n`.
    GuardFromRolls,
    /// Allies next to it cannot be captured with moves of up to `n`.
    GuardBeside,
    /// The ally just behind it cannot be captured.
    GuardBehind,
    /// The allies in a row with it cannot be captured.
    GuardLine,
    /// Safe squares protect it with the key.
    SafeWithKey,
    /// It cannot be captured after a turn in which it did not move.
    ShieldIdle,
    /// It duels its captor, with `n` added. With a `reach`, only while no other
    /// pawn is that near.
    DuelCaptor,
    /// It can move `n` out of a capture.
    Dodge,
    /// It is captured instead of the carrier on its square.
    Bodyguard,
    /// It can join a lone ally within `reach` to stop its capture.
    JoinToProtect,
    /// It can give the key to an ally within `reach` before it is captured.
    SaveKeyOnCapture,
    /// It goes to its start instead of home.
    SoftLanding,
    /// Its captor goes home.
    Retribution,
    /// Its captor cannot move on its next turn.
    StunCaptor,
    /// It can capture who captures its carrier within `reach`.
    Avenger,
    /// The next bank after a capture of its team is `n` higher.
    BankAfterLoss,

    // Points and banking.
    /// Rolls banked on it are worth `n` more.
    BankMore,
    /// Rolls banked on it are worth `n`.
    BankFlat,
    /// Rolls banked on it can be split with up to `n` others.
    BankSplit,
    /// It can bank another roll, but up to `n` loses both.
    BankAgain,
    /// It can bank at home, up to `n` points.
    BankAtHome,
    /// It can be given points at home, up to `n`.
    HomeVault,
    /// Its team can bank up to `n` on other pawns while it has the key.
    BankBesideKey,
    /// It can build a second key, and hold up to `n` points for it.
    TwinKey,
    /// Foes on its safe square cannot bank.
    BanBankOnSafe,
    /// Foes within `reach` cannot bank.
    BanBankNear,
    /// Foes within `reach` bank `n` less.
    TaxBank,
    /// It takes `n` of what foes bank within `reach`.
    TitheBank,
    /// It may move `n` after a bank.
    MoveAfterBank,
    /// It may move `n` when a bank takes it to `reach` points.
    MoveAtPoints,
    /// It cannot be captured after a bank.
    ShieldAfterBank,
    /// It gets `n` points for each 6.
    PointsOnSix,
    /// It gets `n` points when its turn starts, without a key in the team.
    TurnPoints,
    /// It gets `n` points when its turn ends, with a key, up to `reach` points.
    PointsWithKey,
    /// A loaded ally gets `n` points when its turn starts, without a key.
    TurnPointsForAlly,
    /// It can give `n` points to an ally within `reach` when its turn starts.
    DripFeed,
    /// It gives and takes points and the key on the next squares too.
    GiveBeside,
    /// It and the ally it marks give each other points anywhere.
    PenPal,

    // The key.
    /// It builds the key with `n` points.
    KeyCost,
    /// Allies on its square build the key with `n` points.
    KeyCostHere,
    /// Its team builds the key with `n` points.
    TeamKeyCost,
    /// Foe teams with one pawn left need `n` more points.
    FoeLastKeyCost,
    /// Its key cannot be passed nor given.
    KeepKey,
    /// It rolls again when it builds the key.
    RollOnKey,
    /// It can pass the key it has just built.
    PassOnKey,
    /// It may move `n` when its team builds a key.
    MoveOnKey,
    /// The gate of a team that builds a key is shut.
    ShutGateOnKey,
    /// It goes into the hallway when it gets the key at the gate.
    EnterOnKey,
    /// The key goes to it instead of being destroyed.
    BackupKey,
    /// It gets `n` points when the key is destroyed.
    PointsOnLostKey,

    // Passing the key.
    /// Its passes only go forward, up to `n` times the roll.
    PassForward,
    /// Its passes go `n` farther.
    PassFrom,
    /// Passes to it go `n` farther.
    PassTo,
    /// Its passes reach a safe square from another, within `reach`.
    PassSafeToSafe,
    /// Its passes reach any ally.
    PassAnywhere,
    /// Foe passes across it go `n` less far.
    JamPass,
    /// Foes within `reach` cannot pass.
    BanPassFrom,
    /// Foe passes cannot end within `reach`.
    BanPassTo,
    /// It duels passes `reach` away too.
    WatchPasses,
    /// It can duel passes twice, for `n` points.
    BribeDuel,
    /// Its passes to the ally picked before the roll skip the duels.
    SkipDuels,
    /// Foes next to its team do not duel its passes.
    CoverPasses,
    /// Foes between it and its carrier, within `reach`, do not duel.
    Crossfire,
    /// Its side can roll again in a duel over a pass from it or to it.
    RerollDuel,
    /// Its roll in a duel can count as `n`.
    FixDuel,
    /// Higher rolls of the foes that duel its passes count as `n`.
    CapFoeDuel,
    /// Allies on the way of its passes add 1 each to its duels, up to `n`.
    EscortDuel,
    /// Foes that lose a duel to its passes go home.
    StrikeDuelLoser,
    /// The key of a lost duel stays where the foe is.
    DropLostKey,
    /// It can move `n` towards the target of a pass it stops.
    MoveOnStop,
    /// Its team moves `n` when it stops a pass.
    TeamMoveOnStop,
    /// It cannot be captured after a pass reaches it.
    ShieldOnCatch,
    /// It can move what is left of the roll after a pass from it.
    FollowPass,
    /// A pass to it can go on with what is left of the roll.
    RelayPass,

    // The hallway and the goal.
    /// It duels foe carriers at gates up to `reach` ahead.
    GateDuel,
    /// It gets `n` points when its carrier enters.
    PointsOnEntry,
    /// Its team rolls again when its carrier enters.
    RollOnEntry,
    /// Its team may move `n` each when its carrier enters.
    MoveOnEntry,
    /// An ally gets `n` points when it gets to the goal.
    PointsAtGoal,
    /// The next key costs `n` when it gets to the goal.
    KeyCostAtGoal,
    /// It rolls again when it gets to the goal.
    RollAtGoal,
    /// Its team may move `n` when a foe gets to the goal.
    MoveOnFoeGoal,

    // Rolls and turns.
    /// A roll of `n` gives another, like a 6.
    LuckyRoll,
    /// After `n` turns without a 6, a roll is a 6.
    PitySix,
    /// It moves `n` if its guess of a foe's roll is right.
    GuessRoll,
    /// It can change a foe's roll by `n`.
    ShiftFoeRoll,
    /// It can pay `n` points to reroll a foe's roll.
    RerollFoe,
    /// The next 6 of the team it chose is an `n`.
    Hex,
    /// It chooses who uses a foe's roll.
    ChooseRollUser,
    /// It cancels the penalty for three sixes.
    CancelPenalty,
    /// Another action with the same roll, once it is used.
    UseRollTwice,
    /// Its team has another roll with no pawns on the track.
    RollIfNoneOut,
    /// It moves with the roll it kept when its turn starts.
    MoveStoredRoll,
    /// It can move with the roll it kept when a foe's turn starts.
    MoveStoredRollOnFoeTurn,
    /// It can move with a roll of its own when a foe's turn starts.
    RollOnFoeTurn,
    /// It can swap places with an ally when a foe's turn starts.
    SwapOnFoeTurn,
    /// A foe barrier within `reach` breaks when its turn starts.
    BreakBarrier,
    /// A foe barrier just ahead breaks when its turn starts.
    BreakBarrierAhead,
    /// It can swap places with an ally next to it when its turn starts.
    SwapBeside,
    /// An ally next to it cannot be captured from the start of its turn.
    ShieldBeside,
    /// It may step towards a foe carrier within `reach`.
    StalkCarrier,
    /// Allies within `reach` may step towards it.
    RallyAllies,
    /// It may move `n` at the end of a turn without a 6.
    MoveIfNoSix,
    /// It can leave its marker next to it when its turn ends.
    MarkBeside,
    /// It can go back to where it was when its turn started.
    Retrace,

    // Before the match, and other abilities.
    /// Its team's next pick is right after it.
    PickAgain,
    /// Its team bans an ability after picking it.
    BanAbility,
    /// Its team picks one more ability.
    SparePick,
    /// It has the ability of an ally.
    CopyAlly,
    /// It and an ally start on the board.
    StartOut,
    /// It starts on a safe square of its row.
    StartOnSafe,
    /// It leaves its marker in its row before the match.
    MarkRow,
    /// Foes next to it cannot use their abilities.
    Dazzle,
}

impl Rule {
    /// As many words of 64 bits as it takes to have one per rule.
    pub(super) const WORDS: usize = Self::Dazzle as usize / 64 + 1;
}

/// A circumstance of the pawn that has the ability, or of its team.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Carrier,
    NotCarrier,
    HasPoints,
    /// Neither points nor the key.
    Unloaded,
    /// From the first number to the second.
    PointsBetween(u32, u32),
    /// Nobody makes it impossible to capture.
    Unshielded,

    OnSafe,
    OnStart,
    /// From its start to the next one.
    OnFirstRow,
    /// Up to this many steps before its gate.
    NearGate(usize),
    /// No other pawn is this near.
    Alone(usize),
    /// No foe is up to this many steps behind.
    NoFoeBehind(usize),
    /// A foe is on a square next to it.
    FoeBeside,
    /// An ally is on a square next to it.
    AllyBeside,
    /// There are allies up to this many steps ahead, and behind.
    Flanked(usize),
    /// Just behind a barrier of its team.
    BehindBarrier,
    /// On three squares in a row with two allies.
    InLine,
    /// Behind all the others of its team.
    Rear,

    /// Its team has no key.
    TeamKeyless,
    /// The key is with an ally on the track.
    AllyCarrier,
    AllOut,
    /// At least this many are at home.
    AtHome(usize),
    /// At least this many are at the goal.
    AtGoal(usize),
    /// All but one are at the goal.
    OneLeft,
    /// It has fewer at the goal than every other team.
    LastTeam,

    /// Before the first roll of its turn.
    TurnStart,
    /// Before the first roll or after any.
    NotBetweenRolls,
}

/// One rule that an ability changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub rule: Rule,
    /// How much: what it counts depends on the rule.
    pub n: i64,
    /// How far from the pawn it works.
    pub reach: usize,
    /// It only works while all of these hold.
    pub when: &'static [When],
}

impl Change {
    const fn n(self, n: i64) -> Self {
        Self { n, ..self }
    }

    const fn reach(self, reach: usize) -> Self {
        Self { reach, ..self }
    }

    const fn when(self, when: &'static [When]) -> Self {
        Self { when, ..self }
    }
}

const fn on(rule: Rule) -> Change {
    Change {
        rule,
        n: 0,
        reach: 0,
        when: &[],
    }
}

/// What a power is paid with, besides points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    Free,
    /// Free, but only before a roll: the dice waits for the player.
    BeforeRoll,
    Roll,
    /// The roll is still there after it, though maybe not the same.
    ChangesRoll,
    Bonus,
    /// It takes a roll and keeps it, to use it for free later.
    KeepsRoll,
}

/// The rolls, or bonuses, that a power can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rolls {
    Any,
    Only(u32),
    Not(u32),
    AtLeast(u32),
    AtMost(u32),
}

impl Rolls {
    pub(super) fn fit(self, value: u32) -> bool {
        match self {
            Self::Any => true,
            Self::Only(n) => value == n,
            Self::Not(n) => value != n,
            Self::AtLeast(n) => value >= n,
            Self::AtMost(n) => value <= n,
        }
    }
}

/// Where a pawn has to be to use its power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Track,
    Hallway,
    Anywhere,
}

/// The pawns a power can be used on, up to some squares away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Foes(usize),
    Allies(usize),
    Both(usize),
    /// Its team, wherever they are.
    Team,
    AtHome,
}

/// What a target has to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Lone,
    HasPoints,
    Unloaded,
    NotCarrier,
    /// It can be captured: nothing makes it impossible.
    Unshielded,
    Unmarked,

    /// As far as the roll, or less.
    InRoll,
    /// Exactly as far as the roll.
    AtRoll,
    /// Not on the same square.
    Apart,
    /// On neither the same square nor the ones next to it.
    NotBeside,
    /// Up to this many steps ahead.
    Ahead(usize),
    JustBehind,

    OnSafe,
    OffSafe,
    /// The pawn with the power is not on a safe square either.
    FromOffSafe,
    OffStart,

    /// It can move this many squares.
    CanMove(i64),
    CanComeOut,
    /// It can take the points of the pawn.
    CanTakePoints,
    HasAbility,
    /// It has an ability that is not for once per game.
    HasLendable,
}

/// Who uses the second part of a roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// An ally on the track.
    Ally,
    /// Another pawn in the hallway.
    InHallway,
    /// The same pawn, for anything.
    Itself,
}

/// What a power does. The target, if it has any, is picked first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    // To the roll.
    /// It is a 6, for the pawn.
    MakeSix,
    /// It is rolled again, for the pawn only or not.
    Reroll {
        own: bool,
    },
    /// The same, once each turn.
    RerollEachTurn,
    /// It is its opposite face.
    Flip,
    /// Another one is added. Over this, both are lost.
    AddRoll(u32),
    /// It is added to the next one.
    AddToNext,
    Split(Rest),
    /// It is used again for another kind of action.
    UseTwice,
    /// The pawn keeps it, for a [`Rule`] to use it.
    Store,
    /// It is kept to bank it once the team has no key.
    StoreBank,
    /// It is kept to pass the key.
    StorePass,
    /// The key is passed to an ally chosen before rolling.
    PassBlind,
    /// More rolls.
    AddRolls(usize),
    /// One more, at any time.
    BuyRoll,

    // To the places of its team.
    BringOut,
    /// It goes home, and another comes out on its square.
    TakePlace,
    /// It swaps places with the target, ally or foe.
    Swap,
    SwapWithCarrier,
    /// It goes to the target's square.
    JumpTo,
    /// The target comes to its square.
    Summon,
    /// It goes back to the last safe square.
    Retreat,
    /// It moves up to this many squares, for its price each.
    BuySteps(u32),
    /// It moves back and banks the same roll.
    BackAndBank,
    MoveTarget(i64),
    MoveCarrier(i64),
    MoveAllies(i64),
    /// Its barrier moves one square.
    MoveBarrier,
    /// Nobody captures it, or the target.
    ShieldSelf,
    ShieldTarget,

    // To foes.
    /// It goes back as much as the roll.
    PushByRoll,
    Push(i64),
    PushAll(i64),
    /// It comes next to the pawn.
    Lure,
    SendToStart,
    SendHome,
    SwapFoes,
    /// It does not move on its next turn.
    Stun,
    /// It can be captured on safe squares.
    Mark,
    /// The next 6 of a team is something else: see [`Rule::Hex`].
    Hex,
    /// The next key of a team costs more.
    RaiseCost(u32),
    /// The gate of a team is shut.
    ShutGate,
    /// No other team can bank.
    BanBanks,

    // To points and the key.
    TakePoints(u32),
    /// Up to this many points come from the target.
    CollectPoints(u32),
    /// Its points go to the target, with duels as in a pass.
    SendPoints,
    ChoosePenPal,
    /// It destroys the key, for this many points.
    DestroyKey(u32),
    /// The key comes to it.
    CallKey,
    /// It passes the key as with this roll.
    PassWith(u32),
    /// It passes the key to an empty safe square.
    PassToSquare,

    // Markers.
    /// It leaves its points on a square next to it.
    DropPoints,
    /// It leaves the key on its square.
    DropKey,
    /// On an empty square next to it, until its next turn.
    MarkBeside,
    /// Away from the safe squares, with this many at most.
    MarkPlain(usize),
    /// On a safe square within a reach.
    MarkSafe(usize),
    /// The same, one at a time.
    MarkSafeOnce(usize),
    /// The same, until its next turn.
    MarkSafeForTurn(usize),
    /// Any empty squares, this many.
    MarkEmpty(usize),
    /// An empty square that is not safe.
    MarkUnsafe,
    RemoveMarker,

    // To abilities.
    /// It has the target's until the end of the turn.
    Borrow {
        once_per_game: bool,
    },
    /// Two pawns of its team swap theirs.
    SwapTeamKits,
    /// It and the target swap theirs.
    SwapKits,
    Disarm,
}

/// What a player can start with an ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    pub cost: Cost,
    pub deed: Deed,
    /// Points it takes.
    pub price: u32,
    pub rolls: Rolls,
    pub when: &'static [When],
    pub place: Place,
    /// Whom it is used on. It needs somebody.
    pub on: Option<Side>,
    pub fits: &'static [Fit],
    /// The limit of the ability is not for this, but for what comes later.
    pub unlimited: bool,
}

impl Power {
    const fn price(self, price: u32) -> Self {
        Self { price, ..self }
    }

    const fn rolls(self, rolls: Rolls) -> Self {
        Self { rolls, ..self }
    }

    const fn when(self, when: &'static [When]) -> Self {
        Self { when, ..self }
    }

    const fn place(self, place: Place) -> Self {
        Self { place, ..self }
    }

    const fn on(self, side: Side, fits: &'static [Fit]) -> Self {
        Self {
            on: Some(side),
            fits,
            ..self
        }
    }

    const fn unlimited(self) -> Self {
        Self {
            unlimited: true,
            ..self
        }
    }
}

const fn can(cost: Cost, deed: Deed) -> Power {
    Power {
        cost,
        deed,
        price: 0,
        rolls: Rolls::Any,
        when: &[],
        place: Place::Track,
        on: None,
        fits: &[],
        unlimited: false,
    }
}

/// What a marker does. "Its team" is the one that left it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    // To the square.
    Safe,
    Unsafe,
    /// Safe only for its team.
    TeamSafe,
    /// It blocks every pawn.
    Wall,

    // To a pawn that stops on it. Those go once they are used.
    /// Its team takes the points left there; a foe destroys them.
    Points,
    /// The same, with the key.
    Key,
    /// A lone foe goes home.
    Snare,
    /// A foe goes home.
    Pit,
    /// A foe loses its points.
    Thief,
    /// A foe does not move on its next turn.
    Net,
    /// The pawn that left it gets points, and moves it up to some squares away.
    Treasure {
        points: u32,
        reach: usize,
    },

    // These stay.
    /// Any pawn can jump to the other one.
    Wormhole,
    /// Its team moves some squares.
    Boost(i64),
    /// Foes move some squares.
    Slip(i64),
    /// Any pawn loses its points.
    Fire,
    /// Its team rolls again.
    Roll,
    /// Its team cannot be captured.
    Shield,

    // To a pawn of its team.
    /// It banks more on it.
    Bank(i64),
    /// It gets points when it goes past.
    Mile(u32),
    /// It moves double from it, without capturing.
    Double,
}

/// Everything an ability does.
#[derive(Clone, Copy, Debug, Default)]
pub struct Parts {
    pub changes: &'static [Change],
    pub power: Option<Power>,
    pub marker: Option<Marker>,
}

impl Parts {
    const fn power(self, power: Power) -> Self {
        Self {
            power: Some(power),
            ..self
        }
    }

    const fn marker(self, marker: Marker) -> Self {
        Self {
            marker: Some(marker),
            ..self
        }
    }
}

const fn changes(changes: &'static [Change]) -> Parts {
    Parts {
        changes,
        power: None,
        marker: None,
    }
}

const fn power(power: Power) -> Parts {
    changes(&[]).power(power)
}

use Cost::{BeforeRoll, Bonus, ChangesRoll, Free, KeepsRoll, Roll};
use Side::{Allies, Both, Foes, Team};
use When::*;

/// What every ability does, by its name in `abilities.txt`.
#[rustfmt::skip]
pub(super) static ABILITIES: &[(&str, Parts)] = &[
    // Leaving Home
    ("Homebody", changes(&[on(Rule::ExtraRollOnFive)])),
    ("Side Door", changes(&[on(Rule::ExitToSafe).reach(20)])),
    ("Twin Exit", changes(&[on(Rule::ExitTogether)])),
    ("Doorstep Ambush", changes(&[on(Rule::ExitAmbush).reach(6)])),
    ("Ignition", changes(&[on(Rule::ExitPoints).n(10).when(&[TeamKeyless])])),
    ("Changing Places", changes(&[on(Rule::ExitSwap)])),
    ("Five's Echo", changes(&[on(Rule::ExitMovesIt).n(10)])),
    ("Bail", changes(&[on(Rule::ExitEachTurn)])),
    ("Vault", changes(&[on(Rule::HomeVault).n(14)])),
    ("Changeover", changes(&[on(Rule::FreeFive)])
        .power(can(Roll, Deed::TakePlace).rolls(Rolls::Only(SPAWN_ROLL)).when(&[NotCarrier, AtHome(1)]))),
    ("Slow Starter", changes(&[on(Rule::ExitOn).n(4), on(Rule::HalfFirstMove)])),
    ("Lifeline", changes(&[on(Rule::FreeCaptured)])),
    ("Hopeful", changes(&[on(Rule::ExitRoll).n(5)])),

    // Moving on the Main Track
    ("Nudge", changes(&[on(Rule::TuneRoll).n(1)])),
    ("Reverse Gear", changes(&[on(Rule::MoveBack)])),
    ("Split Step", power(can(ChangesRoll, Deed::Split(Rest::Ally)).rolls(Rolls::AtLeast(2)))),
    ("Ferry", changes(&[on(Rule::Ferry)])),
    ("Safe Hop", changes(&[on(Rule::HopToSafe).n(1)])),
    ("Switcheroo", power(can(Roll, Deed::Swap).on(Allies(ANY), &[Fit::Ahead(ANY), Fit::InRoll]))),
    ("Herder", power(can(Roll, Deed::PushByRoll).on(Foes(6), &[Fit::Lone, Fit::Unloaded]))),
    ("Double Time", power(can(Roll, Deed::AddToNext).rolls(Rolls::Only(AGAIN_ROLL)))),
    ("Magnet", changes(&[on(Rule::AttractAlly).reach(3)])),
    ("Stored Step", changes(&[on(Rule::MoveStoredRoll)])
        .power(can(Roll, Deed::Store).when(&[Unshielded]))),
    ("Springboard", changes(&[on(Rule::StrideFromHere).n(1)])),
    ("Leapfrog", changes(&[on(Rule::SkipAllies)])),
    ("Teleporter", power(can(Free, Deed::Swap).on(Foes(ANY), &[]))),
    ("Scout", changes(&[on(Rule::StrideOverSafe).n(1)])),
    ("Quake", power(can(Free, Deed::PushAll(1)))),
    ("Stop Short", changes(&[on(Rule::StopEarly)])),
    ("Homeward", changes(&[on(Rule::Stride).n(1).when(&[NearGate(10)])])),
    ("Push Your Luck", changes(&[on(Rule::PushLuck).n(2)])),
    ("Snag", changes(&[on(Rule::StopFirstPast)])),
    ("Lure", power(can(Free, Deed::Lure).on(Foes(3), &[Fit::Lone, Fit::NotBeside]))),

    // Rolls, Sixes and Actions
    ("Lucky One", changes(&[on(Rule::LuckyRoll).n(1).when(&[OnSafe])])),
    ("Long Six", changes(&[on(Rule::SixAs).n(12), on(Rule::SixAsEndsRolls)])),
    ("Loaded Die", power(can(ChangesRoll, Deed::MakeSix).rolls(Rolls::Not(AGAIN_ROLL)))),
    ("Half and Half", power(can(ChangesRoll, Deed::Split(Rest::Itself)).rolls(Rolls::AtLeast(2)))),
    ("Second Chance", power(can(ChangesRoll, Deed::Reroll { own: true }))),
    ("Drain", power(can(Roll, Deed::TakePoints(3)).on(Foes(6), &[Fit::HasPoints]))),
    ("Swap Meet", power(can(Roll, Deed::Swap)
        .on(Foes(ANY), &[Fit::Lone, Fit::InRoll, Fit::Unloaded, Fit::OffSafe, Fit::FromOffSafe]))),
    ("Double or Nothing", power(can(Roll, Deed::AddRoll(7)))),
    ("Mirror", power(can(ChangesRoll, Deed::Flip).rolls(Rolls::AtMost(6)))),
    ("Talisman", changes(&[on(Rule::CancelPenalty)])),
    ("Six Swap", power(can(Roll, Deed::Swap).rolls(Rolls::Only(AGAIN_ROLL)).when(&[NotCarrier])
        .on(Allies(ANY), &[Fit::NotCarrier]))),
    ("Sixpence", changes(&[on(Rule::PointsOnSix).n(1)])),
    ("Tiptoe", changes(&[on(Rule::SixAs).n(1)])),
    ("Steady", changes(&[on(Rule::RollAs).n(3)])),
    ("Encore", changes(&[on(Rule::UseRollTwice)]).power(can(ChangesRoll, Deed::UseTwice))),
    ("Cool Down", changes(&[on(Rule::MoveIfNoSix).n(1)])),
    ("Hex", changes(&[on(Rule::Hex).n(1)])
        .power(can(Free, Deed::Hex).place(Place::Anywhere).when(&[NotBetweenRolls]))),
    ("Pity Six", changes(&[on(Rule::PitySix).n(3)])),
    ("Clean Break", changes(&[on(Rule::RollIfNoneOut)])),

    // Acting on Foes' Turns
    ("Interrupt", changes(&[on(Rule::RollOnFoeTurn)])),
    ("Tithe", changes(&[on(Rule::TitheBank).n(1).reach(6).when(&[TeamKeyless])])),
    ("Shield Wall", changes(&[on(Rule::JoinToProtect).reach(2).when(&[NotCarrier])])),
    ("Meddler", changes(&[on(Rule::ShiftFoeRoll).n(1)])),
    ("Prophet", changes(&[on(Rule::GuessRoll).n(6)])),
    ("Ready Stance", changes(&[on(Rule::MoveStoredRollOnFoeTurn)])
        .power(can(Roll, Deed::Store).when(&[Unshielded]))),
    ("Overrule", changes(&[on(Rule::ChooseRollUser)])),
    ("Panic Button", changes(&[on(Rule::SwapOnFoeTurn).when(&[NotCarrier])])),

    // Capturing
    ("Backstab", changes(&[on(Rule::CaptureBack)])),
    ("Ambush", changes(&[on(Rule::Ambush)])),
    ("Point Thief", changes(&[on(Rule::StealPoints).n(5).when(&[TeamKeyless])])),
    ("Snare", changes(&[on(Rule::MarkBeside)]).marker(Marker::Snare)),
    ("Pincer", changes(&[on(Rule::Pincer)])),
    ("Hunter's Mark", changes(&[on(Rule::MarkPrey)])),
    ("Trampler", changes(&[on(Rule::CapturePast)])),
    ("Hunter's Eye", changes(&[on(Rule::TuneCapture).n(1)])),
    ("Tag Team", changes(&[on(Rule::MoveOnCapture).n(5)])),
    ("Exile", power(can(Free, Deed::SendToStart).on(Foes(ANY), &[Fit::Lone, Fit::Unloaded, Fit::OffStart]))),

    // Capture and Home Bonuses
    ("Legacy", changes(&[on(Rule::KeyCostAtGoal).n(12)])),
    ("Nemesis", changes(&[on(Rule::NemesisBonus).n(40)])),
    ("Top-up", changes(&[on(Rule::BonusDie)])),
    ("Bonus Shield", changes(&[on(Rule::ShieldBonusMover)])),
    ("Bonus Ban", changes(&[on(Rule::BanBonus).reach(6)])),
    ("Glutton", changes(&[on(Rule::BonusStride).n(2)])),
    ("Puppeteer", changes(&[on(Rule::PickBonusUser)])),
    ("Fine Tune", changes(&[on(Rule::TuneBonus).n(1)])),
    ("Cash Register", changes(&[on(Rule::BonusPoints).n(1)])),
    ("Exchange", power(can(Bonus, Deed::AddRolls(2)).rolls(Rolls::AtLeast(20)))),
    ("Consolation", changes(&[on(Rule::MoveOnFoeGoal).n(5)])),

    // Getting Captured
    ("Hard Target", changes(&[on(Rule::DuelCaptor).when(&[NotCarrier])])),
    ("Soft Landing", changes(&[on(Rule::SoftLanding)])),
    ("Retribution", changes(&[on(Rule::Retribution)])),
    ("Long Memory", changes(&[on(Rule::Grudge)])),
    ("Thorns", changes(&[on(Rule::StunCaptor)])),
    ("Watchdog", changes(&[on(Rule::FoeCaptureBonus).n(10)])),
    ("Slippery", changes(&[on(Rule::Dodge).n(1)])),
    ("Guard Stance", changes(&[on(Rule::ShieldIdle).when(&[Unloaded])])),

    // Safe Squares
    ("Squatter", changes(&[on(Rule::BanStopOnSafe)])),
    ("Rest Stop", changes(&[on(Rule::BankMore).n(1).when(&[OnSafe])])),
    ("Mark the Spot", power(can(Free, Deed::MarkPlain(2))).marker(Marker::Safe)),
    ("Fault Line", power(can(Free, Deed::MarkSafeForTurn(6))).marker(Marker::Unsafe)),
    ("No Loitering", changes(&[on(Rule::BanBankOnSafe)])),
    ("Safe Cracker", changes(&[on(Rule::CaptureOnSafe)])),
    ("Mark", power(can(Free, Deed::Mark).on(Foes(ANY), &[Fit::Unmarked]))),
    ("Shelter Seeker", changes(&[on(Rule::StepToSafe).n(1)])),
    ("Trapper", power(can(Free, Deed::MarkSafe(ANY))).marker(Marker::Thief)),
    ("Station Master", changes(&[on(Rule::MoveAllyOnSafe).n(1)])),
    ("Safe Swap", power(can(Roll, Deed::Swap).rolls(Rolls::Only(1)).when(&[NotCarrier])
        .on(Allies(ANY), &[Fit::NotCarrier, Fit::OnSafe]))),
    ("Lucky Landing", changes(&[on(Rule::RollOnSafe)])),
    ("Bouncer", changes(&[on(Rule::HoldOnSafe).n(4)])),
    ("Exposer", changes(&[on(Rule::ExposeFoes).reach(1)])),
    ("Vandal", power(can(Free, Deed::MarkSafe(ANY))).marker(Marker::Unsafe)),

    // Barriers
    ("Dissolve", changes(&[on(Rule::BreakBarrier).reach(6)])),
    ("Long Barrier", changes(&[on(Rule::LongBarrier)])),
    ("Toll Gate", changes(&[on(Rule::BarrierToll).n(2)])),
    ("Battering Ram", changes(&[on(Rule::RamBarrier).n(1)])),
    ("Echo Barrier", changes(&[on(Rule::LeaveWall)])),
    ("Creeping Wall", power(can(Free, Deed::MoveBarrier))),
    ("Tripwire", changes(&[on(Rule::BlockShortMoves).n(2)])),
    ("Breach", changes(&[on(Rule::OpenBarriers).reach(1)])),
    ("Ghost", changes(&[on(Rule::PassBarriers)])),
    ("Barricade", power(can(Free, Deed::MarkBeside)).marker(Marker::Wall)),

    // Banking Points
    ("Fuel", power(can(Free, Deed::BuySteps(3)).price(2))),
    ("Interference", changes(&[on(Rule::BanBankNear).reach(2)])),
    ("Split Bank", changes(&[on(Rule::BankSplit).n(2)])),
    ("Home Savings", changes(&[on(Rule::BankAtHome).n(10)])),
    ("Side Step", changes(&[on(Rule::MoveAfterBank).n(1)])),
    ("Deposit Guard", changes(&[on(Rule::ShieldAfterBank).when(&[NotCarrier])])),
    ("Flat Rate", changes(&[on(Rule::BankFlat).n(4)])),
    ("Fallback", power(can(Roll, Deed::BackAndBank))),
    ("Wire Transfer", power(can(Roll, Deed::CollectPoints(3)).when(&[TeamKeyless]).on(Team, &[Fit::HasPoints]))),
    ("Tax Man", changes(&[on(Rule::TaxBank).n(1).reach(6)])),
    ("Sympathy", changes(&[on(Rule::BankAfterLoss).n(2)])),
    ("Parlay", changes(&[on(Rule::BankAgain).n(2)])),

    // The Cap and Forging the Key
    ("Personal Key", changes(&[on(Rule::KeyCost).n(12), on(Rule::KeepKey)])),
    ("Hot Start", changes(&[on(Rule::RollOnKey)])),
    ("Blacksmith", changes(&[on(Rule::KeyCostHere).n(13)])),
    ("Underdog", changes(&[on(Rule::TeamKeyCost).n(13).when(&[LastTeam])])),
    ("Rush Hour", changes(&[on(Rule::MoveOnKey).n(3)])),
    ("Sabotage", power(can(Free, Deed::RaiseCost(3)))),
    ("Final Key", changes(&[on(Rule::TeamKeyCost).n(8).when(&[OneLeft])])),
    ("Stall", changes(&[on(Rule::FoeLastKeyCost).n(3)])),

    // One Key per Team
    ("Discard", power(can(Free, Deed::DestroyKey(8)).when(&[Carrier, TurnStart]))),
    ("Lockdown", changes(&[on(Rule::BanBankNear).reach(6).when(&[Carrier])])),
    ("Patient Saver", changes(&[on(Rule::PointsWithKey).n(1).reach(6).when(&[NotCarrier])])),
    ("Twin Key", changes(&[on(Rule::TwinKey).n(20)])),
    ("Stockpile", power(can(KeepsRoll, Deed::StoreBank))),
    ("Bursar", changes(&[on(Rule::BankBesideKey).n(5)])),
    ("Restless", changes(&[on(Rule::Stride).n(1).when(&[TeamKeyless])])),

    // Donating and Handing Over
    ("Fly-By", changes(&[on(Rule::DonatePassing)])),
    ("Point Courier", power(can(Roll, Deed::SendPoints).when(&[HasPoints])
        .on(Allies(ANY), &[Fit::Ahead(ANY), Fit::InRoll, Fit::CanTakePoints]))),
    ("Drip Feed", changes(&[on(Rule::DripFeed).n(2).reach(3)])),
    ("Pen Pal", changes(&[on(Rule::PenPal)])
        .power(can(Free, Deed::ChoosePenPal).on(Allies(ANY), &[]).unlimited())),
    ("Running Handoff", changes(&[on(Rule::HandKeyPassing).when(&[Carrier])])),
    ("Dead Drop", power(can(Free, Deed::DropKey).when(&[Carrier])).marker(Marker::Key)),
    ("Homing Key", power(can(Free, Deed::CallKey).when(&[AllyCarrier]))),
    ("Cache", power(can(Free, Deed::DropPoints).when(&[HasPoints])).marker(Marker::Points)),

    // The Exposed Carrier
    ("Heavy Key", changes(&[on(Rule::StrideCap).n(4).when(&[Carrier]), on(Rule::SafeWithKey)])),
    ("Bodyguard", changes(&[on(Rule::Bodyguard)])),
    ("Rally Key", changes(&[on(Rule::RallyAllies).reach(6).when(&[Carrier])])),
    ("Shuffle", power(can(Free, Deed::Swap).when(&[Carrier]).on(Allies(3), &[]))),
    ("Key Burden", changes(&[on(Rule::Stride).n(-1).when(&[Carrier]), on(Rule::PassFrom).n(2)])),
    ("Backpedal", changes(&[on(Rule::MoveBack).when(&[Carrier])])),
    ("Avenger", changes(&[on(Rule::Avenger).reach(6)])),
    ("Burdened", changes(&[
        on(Rule::Stride).n(-1).when(&[Carrier]),
        on(Rule::GuardFromRolls).n(5).when(&[Carrier]),
    ])),
    ("Key Shuffle", power(can(Free, Deed::SwapWithCarrier).when(&[AllyCarrier]))),
    ("Breakaway", changes(&[on(Rule::QuietStride).n(2).when(&[Carrier, NoFoeBehind(6)])])),

    // Destroyed Keys
    ("Salvage", changes(&[on(Rule::PointsOnLostKey).n(5)])),
    ("Last Breath", changes(&[on(Rule::SaveKeyOnCapture).reach(2)])),
    ("Loose Key", changes(&[on(Rule::DropLostKey)]).marker(Marker::Key)),
    ("Backup Key", changes(&[on(Rule::BackupKey)])),

    // Passing: Cost and Timing
    ("Free Toss", power(can(Free, Deed::PassWith(1)).when(&[Carrier]))),
    ("Hot Hands", changes(&[on(Rule::PassOnKey)])),
    ("Follow Through", changes(&[on(Rule::FollowPass)])),
    ("Held Throw", power(can(KeepsRoll, Deed::StorePass))),
    ("Safe Hands", changes(&[on(Rule::ShieldOnCatch)])),

    // Passing: Range and Target
    ("Drop Zone", power(can(Roll, Deed::PassToSquare).when(&[Carrier])).marker(Marker::Key)),
    ("Relay", changes(&[on(Rule::RelayPass)])),
    ("Hail Mary", changes(&[on(Rule::PassAnywhere)])),
    ("One-Way Street", changes(&[on(Rule::PassForward).n(2)])),
    ("Lighthouse Relay", changes(&[on(Rule::PassSafeToSafe).reach(12).when(&[OnSafe])])),
    ("Long Catch", changes(&[on(Rule::PassTo).n(2)])),

    // Duels
    ("Steady Nerve", changes(&[on(Rule::RerollDuel)])),
    ("Escort Column", changes(&[on(Rule::EscortDuel).n(2)])),
    ("Thunderbolt", changes(&[on(Rule::StrikeDuelLoser)])),
    ("Covered Lane", changes(&[on(Rule::CoverPasses)])),
    ("Dampened Dice", changes(&[on(Rule::CapFoeDuel).n(4)])),
    ("Blind Throw", changes(&[on(Rule::SkipDuels)])
        .power(can(BeforeRoll, Deed::PassBlind).when(&[Carrier]))),

    // Intercepting Foe Passes
    ("Wide Watch", changes(&[on(Rule::WatchPasses).reach(1)])),
    ("Fixed Guard", changes(&[on(Rule::FixDuel).n(4)])),
    ("Bounty Hunter", changes(&[on(Rule::TeamMoveOnStop).n(10)])),
    ("No-Fly Zone", changes(&[on(Rule::BanPassTo).reach(2)])),
    ("Jam", changes(&[on(Rule::JamPass).n(2)])),
    ("Pursuit", changes(&[on(Rule::MoveOnStop).n(3)])),
    ("Smoke", changes(&[on(Rule::BanPassFrom).reach(3)])),

    // The Hallway Gate
    ("Doorstep Entry", changes(&[on(Rule::EnterOnKey)])),
    ("Gate Warden", changes(&[on(Rule::GateDuel).reach(6)])),
    ("Doorstep Bounce", changes(&[on(Rule::TurnAtGate)])),
    ("Change Purse", changes(&[on(Rule::PointsOnEntry).n(3)])),
    ("Parking Spot", changes(&[on(Rule::StopAtGate)])),
    ("Encore Entry", changes(&[on(Rule::RollOnEntry)])),
    ("Side Gate", changes(&[on(Rule::SideGate).when(&[Carrier])])),
    ("Gate Rally", changes(&[on(Rule::MoveOnEntry).n(1)])),
    ("Hall Monitor", changes(&[on(Rule::BanStopAtGate)])),
    ("Door Jam", changes(&[on(Rule::ShutGateOnKey)])),
    ("Lockout", power(can(Free, Deed::ShutGate))),

    // The Hallway and Reaching Home
    ("Bounce Back", changes(&[on(Rule::BounceAtGoal)])),
    ("Hallway Split", power(can(ChangesRoll, Deed::Split(Rest::InHallway))
        .rolls(Rolls::AtLeast(2)).place(Place::Hallway))),
    ("Strategist", power(can(ChangesRoll, Deed::RerollEachTurn).place(Place::Hallway))),
    ("Lamplighter", changes(&[on(Rule::ExitToFirstSafe)])),
    ("Homecoming Gift", changes(&[on(Rule::PointsAtGoal).n(5).when(&[TeamKeyless])])),
    ("Homecoming Roll", changes(&[on(Rule::RollAtGoal)])),
    ("Pension", changes(&[on(Rule::TurnPointsForAlly).n(1).when(&[TeamKeyless])])),
    ("Retired Hero", changes(&[on(Rule::ExitMovesPawn).n(2)])),
    ("Pioneer", changes(&[on(Rule::OvershootGoal)])),

    // Points and Loaded Pawns
    ("Laden Stride", changes(&[
        on(Rule::Stride).n(-1).when(&[HasPoints]),
        on(Rule::GuardFromSteps).n(3).when(&[HasPoints]),
    ])),
    ("Unburdened", changes(&[on(Rule::PassBarrierOnce).when(&[Unloaded])])),
    ("Insured Roll", power(can(ChangesRoll, Deed::Reroll { own: false }).price(2))),
    ("Buy a Roll", power(can(Free, Deed::BuyRoll).price(5))),
    ("Bought Shelter", power(can(Free, Deed::ShieldSelf).price(3).when(&[Unshielded]))),
    ("Paid Muscle", power(can(Free, Deed::Push(1)).price(2).on(Foes(3), &[Fit::Lone]))),
    ("Hush Money", power(can(Free, Deed::Stun).price(4).on(Foes(6), &[Fit::Lone]))),
    ("Retreat Fund", power(can(Free, Deed::Retreat).price(3))),
    ("Ticket Swap", power(can(Free, Deed::Swap).price(3).on(Allies(6), &[]))),
    ("Hired Escort", power(can(Free, Deed::Summon).price(3).on(Allies(6), &[Fit::Apart]))),
    ("Contract", power(can(Free, Deed::SendHome).price(5)
        .on(Foes(ANY), &[Fit::Lone, Fit::Ahead(1), Fit::Unshielded]))),
    ("Protection Money", power(can(Free, Deed::ShieldTarget).price(2).on(Allies(6), &[Fit::NotCarrier]))),
    ("Door Fee", power(can(Free, Deed::BringOut).price(5).on(Side::AtHome, &[Fit::CanComeOut]))),
    ("Second Opinion", changes(&[on(Rule::RerollFoe).n(3)])),
    ("Tip Jar", power(can(Free, Deed::MoveTarget(2)).price(2).on(Allies(ANY), &[Fit::CanMove(2)]))),
    ("Carrier Fare", power(can(Free, Deed::MoveCarrier(2)).price(3))),
    ("Bribe the Ref", changes(&[on(Rule::BribeDuel).n(4)])),
    ("Waypoint", changes(&[on(Rule::StopLoadedHere)])),
    ("Greed Trap", changes(&[on(Rule::LoadedTrap)])),
    ("Fear of Loss", changes(&[on(Rule::BanLoadedStop).reach(2)])),
    ("Milestone", changes(&[on(Rule::MoveAtPoints).n(2).reach(8)])),
    ("Investor", changes(&[on(Rule::TurnPoints).n(1).when(&[PointsBetween(5, 9)])])),
    ("Treasure Map", power(can(Free, Deed::MarkSafeOnce(12)).when(&[TeamKeyless]).unlimited())
        .marker(Marker::Treasure { points: 3, reach: 12 })),
    ("Bank Holiday", power(can(Free, Deed::BanBanks))),

    // Position, Company and Timing
    ("Lone Wolf", changes(&[on(Rule::QuietStride).n(1).when(&[Alone(3)])])),
    ("Hermit", changes(&[on(Rule::DuelCaptor).n(1).reach(3).when(&[NotCarrier])])),
    ("Solo Saver", changes(&[on(Rule::BankMore).n(1).when(&[Alone(3)])])),
    ("Buddy System", changes(&[
        on(Rule::GuardFromSteps).n(2).when(&[NotCarrier, AllyBeside]),
        on(Rule::GuardBeside).n(2),
    ])),
    ("Tandem Step", changes(&[on(Rule::MoveLeftAlly).n(1)])),
    ("Chain Link", changes(&[on(Rule::GiveBeside)])),
    ("Flank Guard", changes(&[on(Rule::GuardBehind)])),
    ("Middle Ground", changes(&[on(Rule::Guard).when(&[NotCarrier, Flanked(3)])])),
    ("Brawler", changes(&[on(Rule::CaptureBonus).n(25).when(&[FoeBeside])])),
    ("Sweeper", power(can(Roll, Deed::JumpTo).when(&[Rear]).on(Allies(6), &[Fit::Lone, Fit::Ahead(6)]))),
    ("Launch Pad", changes(&[on(Rule::QuietStride).n(2).when(&[OnStart])])),
    ("Rival Ground", changes(&[on(Rule::GateDrag).n(1).reach(6)])),
    ("Outpost", changes(&[on(Rule::ExitHere).when(&[OnSafe])])),
    ("Roll Call", changes(&[on(Rule::SwapBeside)])),
    ("Morning Watch", changes(&[on(Rule::ShieldBeside)])),
    ("Wake-Up Call", changes(&[on(Rule::TurnPoints).n(1).when(&[OnSafe])])),
    ("Retrace", changes(&[on(Rule::Retrace)])),
    ("Overtime", changes(&[on(Rule::CaptureRoll)])),
    ("Shadow Escort", changes(&[on(Rule::FollowCarrier)])),
    ("Tether", changes(&[on(Rule::CarrierStride).n(1).reach(6)])),
    ("Crossfire", changes(&[on(Rule::Crossfire).reach(6)])),
    ("Zone of Control", changes(&[on(Rule::StopBeside)])),
    ("Spotter's Mark", changes(&[on(Rule::Spotter)])),
    ("Rally Point", changes(&[on(Rule::ExitHereWithin).reach(12)])),
    ("Shelter", changes(&[on(Rule::Guard).when(&[NotCarrier, BehindBarrier])])),
    ("Siege Line", changes(&[on(Rule::BreakBarrierAhead)])),
    ("Insomniac", changes(&[on(Rule::StepWhenChased).n(1).reach(3)])),
    ("Sniper", power(can(Roll, Deed::SendHome)
        .on(Foes(ANY), &[Fit::Lone, Fit::AtRoll, Fit::OffSafe, Fit::Unshielded]))),
    ("Trail Boss", changes(&[on(Rule::MoveLast).n(1)])),
    ("Picket Line", changes(&[on(Rule::LineBlocks)])),
    ("Look Back", power(can(Roll, Deed::SendHome)
        .on(Foes(ANY), &[Fit::Lone, Fit::JustBehind, Fit::OffSafe, Fit::Unshielded]))),
    ("Gap Filler", changes(&[on(Rule::FillGap)])),
    ("Lodestar", changes(&[on(Rule::SlideHere).reach(2)])),
    ("Footpath", changes(&[on(Rule::MovePassedAlly).n(1)])),
    ("Stalker", changes(&[on(Rule::StalkCarrier).reach(6)])),
    ("Guiding Light", changes(&[on(Rule::StopHere).when(&[OnSafe])])),
    ("Local", changes(&[on(Rule::Stride).n(2).when(&[OnFirstRow])])),
    ("Rubber Band", changes(&[on(Rule::Stride).n(2).when(&[Rear])])),
    ("Linked", changes(&[on(Rule::Partner).n(1)])),
    ("Formation", changes(&[on(Rule::FormationStride).n(1).reach(6)])),
    ("Checkpoint", changes(&[on(Rule::ShieldPassing)])),
    ("Reunion", changes(&[on(Rule::RollOnMeeting)])),
    ("Unity", changes(&[on(Rule::Stride).n(1).when(&[AllOut])])),
    ("Charge", power(can(Free, Deed::MoveAllies(3)))),
    ("Squeeze", changes(&[on(Rule::Squeeze).n(2)])),
    ("Shield Line", changes(&[on(Rule::Guard).when(&[NotCarrier, InLine]), on(Rule::GuardLine).when(&[InLine])])),
    ("Repel", changes(&[on(Rule::BanStopBeside)])),
    ("Scramble", power(can(Free, Deed::SwapFoes))),
    ("Late Bloomer", changes(&[on(Rule::DoubleStride).when(&[AtGoal(2)])])),
    ("Equalizer", power(can(Free, Deed::PushAll(3)).when(&[LastTeam]))),
    ("Backlog", changes(&[on(Rule::Stride).n(1).when(&[AtHome(1)]), on(Rule::Stride).n(1).when(&[AtHome(2)])])),

    // Board Markers
    ("Wormhole", power(can(Roll, Deed::MarkEmpty(2))).marker(Marker::Wormhole)),
    ("Speed Pad", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Boost(3))),
    ("Pothole", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Slip(-2))),
    ("Pitfall", power(can(Roll, Deed::MarkUnsafe)).marker(Marker::Pit)),
    ("Mile Marker", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Mile(1))),
    ("Bank Branch", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Bank(1))),
    ("Bonfire", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Fire)),
    ("Cleaner", power(can(Free, Deed::RemoveMarker))),
    ("Fountain", power(can(Roll, Deed::MarkEmpty(1)).unlimited()).marker(Marker::Roll)),
    ("Tent", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Shield)),
    ("Net", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Net)),
    ("Catapult", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Double)),

    // Setup, the Draft and Abilities
    ("Double Pick", changes(&[on(Rule::PickAgain)])),
    ("Veto", changes(&[on(Rule::BanAbility)])),
    ("Garrison", changes(&[on(Rule::StartOut)])),
    ("Homestead", changes(&[on(Rule::MarkRow)]).marker(Marker::TeamSafe)),
    ("Undecided", changes(&[on(Rule::PickOnExit)])),
    ("Forward Post", changes(&[on(Rule::StartOnSafe)])),
    ("Spare Pick", changes(&[on(Rule::SparePick)])),
    ("Mimic", power(can(Free, Deed::Borrow { once_per_game: false }).on(Both(6), &[Fit::HasLendable]))),
    ("Apprentice", changes(&[on(Rule::CopyAlly)])),
    ("Juggler", power(can(Free, Deed::SwapTeamKits).place(Place::Anywhere).when(&[NotBetweenRolls]))),
    ("Swindler", power(can(Free, Deed::SwapKits).on(Foes(0), &[Fit::HasAbility]))),
    ("Second Nature", power(can(Free, Deed::Borrow { once_per_game: true }).on(Allies(ANY), &[Fit::HasAbility]))),
    ("Disarm", power(can(Free, Deed::Disarm).on(Foes(ANY), &[Fit::HasAbility]))),
    ("Dazzle", changes(&[on(Rule::Dazzle)])),
];
