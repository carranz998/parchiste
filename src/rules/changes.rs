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

use super::AGAIN_ROLL;

/// Any distance.
pub const ANY: usize = usize::MAX;

/// A rule of the match that abilities can change. `n` and `reach` are the ones
/// of the [`Change`]; `reach` is in squares unless it says otherwise. "It" is
/// the pawn with the ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rule {
    // Coming out.
    /// Its team rolls `n` more times when it comes out.
    ExitRolls,
    /// Each ally may move `n` when it comes out.
    ExitMovesAllies,
    /// It can come out where it was captured.
    ExitWhereLost,
    /// It sends home the foes that come out onto its square.
    CatchExits,
    /// It can come out on a safe square up to `reach` past its start.
    ExitToSafe,
    /// It can capture a lone foe up to `reach` ahead when it comes out.
    ExitAmbush,
    /// It can swap places with any pawn when it comes out.
    ExitSwap,
    /// It gets `n` points when it comes out.
    ExitPoints,
    /// It may move `n` when a pawn of its team comes out.
    ExitMovesIt,
    /// A pawn of its team comes out when the turn starts.
    ExitEachTurn,

    // How far a pawn moves.
    /// Its moves are half as long.
    HalfStride,
    /// The moves of allies that go past it are `n` longer, but do not capture.
    StridePast,
    /// Its moves are `n` longer.
    Stride,
    /// Its moves are twice as long, but do not capture.
    DoubleStride,
    /// Its moves are at most `n` long.
    StrideCap,
    /// Each pawn of its formation moves `n` more, within `reach`, but does not
    /// capture.
    FormationStride,
    /// Squares with allies do not count.
    SkipAllies,

    // Other ways to use a roll to move.
    /// It can stop early on a safe square or with an ally.
    StopOnMeeting,
    /// It can stop on a foe carrier up to `reach` ahead, on its way.
    CaptureCarrierPast,
    /// No 6 moves it.
    NoSixMoves,
    /// A 6 takes it from the hallway to the goal.
    GoalOnSix,
    /// It can move back, without capturing.
    MoveBack,
    /// It can move back to capture.
    CaptureBack,
    /// A roll of `n` can take it to the next safe square.
    HopToSafe,
    /// A 6 can move it `n`.
    SixAs,
    /// A 6 used as that gives no other roll.
    SixAsEndsRolls,
    /// Any roll can move it `n`.
    RollAs,
    /// It can capture a lone foe it goes past.
    CapturePast,
    /// Its team does not need the exact roll for the goal.
    OvershootGoal,

    // What stops a pawn.
    /// Barriers do not stop the bonus moves of its team.
    BonusPassBarriers,
    /// It blocks like a barrier off the safe squares.
    WallAlone,
    /// It makes barriers with the key too.
    CarrierWall,
    /// The bonus moves of foes stop before it.
    StopBonus,
    /// No foe carrier goes into its hallway while it is at that gate.
    BlockGate,
    /// Barriers do not stop it.
    PassBarriers,
    /// Foes can go past its barrier if they give it `n` points.
    BarrierToll,
    /// With an ally on the next square, both squares are blocked.
    LongBarrier,
    /// The first foe past it each turn stops on the next square.
    StopFirstPast,
    /// Foes on its safe square need at least `n` to leave.
    HoldOnSafe,
    /// Foes within `reach` cannot use bonuses.
    BanBonus,
    /// Foes cannot stop on its square, if it is safe and nobody's start.
    BanStopOnSafe,
    /// Foes cannot stop next to it.
    BanStopBeside,

    // What comes of a move.
    /// An ally it joins may move as much as it did.
    RelayMove,
    /// It can jump from a start square to the next one.
    Portal,
    /// It cannot be captured after moving with a 6.
    ShieldOnSix,
    /// It gets `n` points instead of another roll when it moves with a 6.
    BankOnSix,
    /// Its team rolls again when it moves with a bonus.
    RollOnBonus,
    /// Loaded foes that go past it lose `n` points.
    TollPoints,
    /// An ally on its square can ride along.
    Ferry,
    /// It may move as much as its carrier.
    FollowCarrier,
    /// It can roll for `n` more, again and again.
    PushLuck,
    /// It can give the key to an ally it goes past.
    HandKeyPassing,
    /// It rolls again when it stops on a safe square.
    RollOnSafe,
    /// An ally within `reach` can join it.
    AttractAlly,
    /// Its team rolls again when two of its pawns meet.
    RollOnMeeting,
    /// A foe between it and an ally goes home when it stops.
    Pincer,
    /// Its team captures the foe it marks each turn from one square away.
    MarkPrey,
    /// It captures a lone foe that stops just ahead.
    Ambush,
    /// A loaded foe that stops next to it goes home.
    LoadedTrap,

    // Capturing.
    /// It can capture one pawn of a barrier, without a bonus.
    SplitBarrier,
    /// A lone foe on the square after its capture goes home too.
    CaptureNext,
    /// Foes within `reach` of its capture lose `n` points.
    CaptureDrains,
    /// The team it captures cannot bank on its next turn.
    CaptureBansBank,
    /// It cannot be captured after a capture.
    ShieldOnCapture,
    /// The team it captures moves another pawn `n` back.
    CapturePushes,
    /// Its points double when it captures.
    CaptureDoubles,
    /// It builds the key when it captures with at least `n` points.
    ForgeOnCapture,
    /// It can have the ability of who it captures.
    TakeAbility,
    /// The bonus of its captures can be split in two.
    SplitBonus,
    /// Up to `n` of the bonus of its captures can be points for it.
    BankBonus,
    /// The bonus of its captures is `n` or nothing.
    GambleBonus,
    /// Its bonus for the goal is `n`.
    GoalBonus,
    /// Its team can double a bonus.
    DoubleBonus,
    /// It takes `n` from the bonuses foes earn within `reach`, and may move it.
    SkimBonus,
    /// It captures on safe squares, without a bonus.
    CaptureOnSafe,
    /// It gets up to `n` of the points of who it captures.
    StealPoints,
    /// It may move `n` when an ally captures.
    MoveOnCapture,
    /// Capturing the foe picked at the start gives a bonus of `n`.
    NemesisBonus,
    /// It chooses who uses the bonus of a foe's capture.
    PickBonusUser,
    /// A die is added to its team's bonuses.
    BonusDie,
    /// It gives another roll at the end of a turn in which it captured.
    CaptureRoll,

    // Being captured.
    /// Teams with at least `n` pawns at the goal cannot capture it.
    GuardFromLeaders,
    /// The squares next to a safe one are safe for it.
    SafeBeside,
    /// Its team can stop a capture.
    StopCapture,
    /// It can pay `n` points to stop its capture.
    PayCaptor,
    /// It can destroy its key to stop its capture.
    BreakKey,
    /// It can pass the key before it is captured.
    PassOnCapture,
    /// It can swap places with its carrier within `reach` to be captured
    /// instead.
    StandIn,
    /// It gives its points to an ally within `reach` before it is captured.
    DonateOnCapture,
    /// It stays where it is, but loses all it has.
    Tough,
    /// Its team can put a captured ally back.
    ReturnCaptured,
    /// Its captor loses its points.
    DrainCaptor,
    /// Its captor goes back to where it came from.
    ReturnCaptor,
    /// Its captor cannot use its ability any more.
    MuteCaptor,
    /// Its team may move `n` when it is captured.
    MoveOnLoss,
    /// It gets up to `n` of the points an ally loses within `reach`.
    SalvagePoints,
    /// Capturing it with the key gives a bonus of `n`.
    PreyBonus,
    /// It cannot be captured.
    Guard,
    /// It cannot be captured with rolls below `n`.
    GuardFromRolls,
    /// Allies next to it cannot be captured.
    GuardBeside,
    /// The allies in a row with it cannot be captured.
    GuardLine,
    /// Safe squares protect it with the key.
    SafeWithKey,
    /// It cannot be captured after a turn in which it did not move.
    ShieldIdle,
    /// It duels its captor, which goes home if it loses.
    DuelCaptor,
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
    /// It can capture who captures its carrier within `reach`.
    Avenger,

    // Points and banking.
    /// Rolls banked on it are worth `n` times as much.
    BankTimes,
    /// A 6 banked on it is worth `n`.
    BankSix,
    /// It holds at most `n` points.
    PointsCap,
    /// It loses all it has if the roll after a bank is a 1.
    LoseOnOne,
    /// It gets `n` points when its team banks on another pawn.
    BankElsewhere,
    /// Its team rolls again when it has just `n` points.
    RollAtPoints,
    /// Its gifts are worth double.
    DoubleGift,
    /// Rolls banked on it can be split with up to `n` others.
    BankSplit,
    /// It can bank another roll, but up to `n` loses both.
    BankAgain,
    /// Its team can bank up to `n` on other pawns while it has the key.
    BankBesideKey,
    /// It can build a second key, and hold up to `n` points for it.
    TwinKey,
    /// Foes within `reach` cannot bank.
    BanBankNear,
    /// It takes `n` of what foes bank within `reach`.
    TitheBank,
    /// It cannot be captured after a bank.
    ShieldAfterBank,
    /// It gets `n` points when its turn starts, without a key in the team.
    TurnPoints,
    /// A loaded ally gets `n` points when its turn starts, without a key.
    TurnPointsForAlly,
    /// It gives and takes points and the key on the next squares too.
    GiveBeside,
    /// It and the ally it marks give each other points anywhere.
    PenPal,

    // The key.
    /// The first key of its team costs `n`.
    FirstKeyCost,
    /// The next key costs `n` once one is destroyed.
    KeyCostAfterLoss,
    /// It may move the points it has over the key's cost.
    MoveOverflow,
    /// It may move to the next safe square, up to `reach` ahead, when it builds
    /// the key.
    SafeOnKey,
    /// It can give the key it has just built to an ally within `reach`.
    GiveOnKey,
    /// The ally it gives the key to cannot be captured.
    ShieldOnHandOver,
    /// Its team rolls again when it gives the key.
    RollOnHandOver,
    /// It builds the key with `n` points.
    KeyCost,
    /// Its team builds the key with `n` points.
    TeamKeyCost,
    /// Its key cannot be passed nor given.
    KeepKey,
    /// It rolls again when it builds the key.
    RollOnKey,
    /// It can pass the key it has just built.
    PassOnKey,
    /// The gate of a team that builds a key is shut.
    ShutGateOnKey,
    /// The key goes to it instead of being destroyed.
    BackupKey,
    /// It gets `n` points when the key is destroyed.
    PointsOnLostKey,

    // Passing the key.
    /// Its passes go `n` times as far.
    PassTimes,
    /// Foe passes cannot go past it, off the safe squares.
    BanPassAcross,
    /// It duels passes twice.
    DuelTwice,
    /// Its passes skip their first duel.
    SkipFirstDuel,
    /// The key of a lost duel stays with its pawn.
    ReturnLostKey,
    /// A foe that stops a pass to it goes home.
    StrikeInterceptor,
    /// It gets `n` points when it stops a pass.
    PointsOnStop,
    /// The target of a pass it stops goes home.
    StrikeReceiver,
    /// The team of a pass it stops cannot pass on its next turn.
    StopBansPass,
    /// Its team rolls again after a pass from it.
    RollOnPass,
    /// Its passes reach any ally.
    PassAnywhere,
    /// Foes within `reach` cannot pass.
    BanPassFrom,
    /// It duels passes `reach` away too.
    WatchPasses,
    /// Its passes to the ally picked before the roll skip the duels.
    SkipDuels,
    /// Its side can roll again in a duel over a pass from it or to it.
    RerollDuel,
    /// Its roll in a duel can count as `n`.
    FixDuel,
    /// Foes that lose a duel to its passes go home.
    StrikeDuelLoser,
    /// Its team moves `n` when it stops a pass.
    TeamMoveOnStop,
    /// It cannot be captured after a pass reaches it.
    ShieldOnCatch,
    /// It can move what is left of the roll after a pass from it.
    FollowPass,
    /// A pass to it can go on with what is left of the roll.
    RelayPass,

    // The hallway and the goal.
    /// Its team may move `n` when it goes into the hallway.
    MoveOnOwnEntry,
    /// It may move to its gate when its carrier goes in.
    GateOnEntry,
    /// Its team cannot be captured after it gets to the goal.
    ShieldAtGoal,
    /// A foe moves `n` back when it gets to the goal.
    PushAtGoal,
    /// An ally gets another ability when it gets to the goal.
    Bequest,
    /// It duels foe carriers at gates up to `reach` ahead.
    GateDuel,
    /// Its team rolls again when its carrier enters.
    RollOnEntry,
    /// An ally gets `n` points when it gets to the goal.
    PointsAtGoal,
    /// It rolls again when it gets to the goal.
    RollAtGoal,

    // Rolls and turns.
    /// Instead of the penalty for three sixes, it moves `n`.
    HatTrick,
    /// It can reroll a foe's roll that would capture it.
    RerollCapture,
    /// It can end a foe's turn after a roll.
    EndFoeTurn,
    /// It can pay `n` points so that a foe's 6 gives no other roll.
    CancelSix,
    /// It can go to the next safe square when a foe's turn starts.
    FleeOnFoeTurn,
    /// It moves `n` if its guess of a foe's roll is right.
    GuessRoll,
    /// It can pay `n` points to reroll a foe's roll.
    RerollFoe,
    /// The next 6 of the team it chose is an `n`.
    Hex,
    /// It chooses who uses a foe's roll.
    ChooseRollUser,
    /// Another action with the same roll, once it is used.
    UseRollTwice,
    /// It can move with a roll of its own when a foe's turn starts.
    RollOnFoeTurn,
    /// A foe barrier within `reach` breaks when its turn starts.
    BreakBarrier,
    /// It can leave its marker next to it when its turn ends.
    MarkBeside,
    /// It can go back to where it was when its turn started.
    Retrace,

    // Before the match, and other abilities.
    /// Foes cannot choose it for the abilities they use.
    Immune,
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
    /// Neither points nor the key.
    Unloaded,
    /// From the first number to the second.
    PointsBetween(u32, u32),
    /// Nobody makes it impossible to capture.
    Unshielded,

    OnSafe,
    /// On three squares in a row with two allies.
    InLine,
    /// Behind all the others of its team.
    Rear,
    /// No ally is on the track.
    OnlyOne,

    /// Its team has no key.
    TeamKeyless,
    /// The key is with an ally on the track.
    AllyCarrier,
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
}

/// The rolls, or bonuses, that a power can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rolls {
    Any,
    Only(u32),
    AtLeast(u32),
    AtMost(u32),
}

impl Rolls {
    pub(super) fn fit(self, value: u32) -> bool {
        match self {
            Self::Any => true,
            Self::Only(n) => value == n,
            Self::AtLeast(n) => value >= n,
            Self::AtMost(n) => value <= n,
        }
    }
}

/// Where a pawn has to be to use its power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Track,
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

    /// Exactly as far as the roll.
    AtRoll,
    /// Up to this many steps ahead.
    Ahead(usize),

    OffSafe,
    OffStart,

    HasAbility,
    /// It has an ability that is not for once per game.
    HasLendable,
    /// It has used up an ability for once per game.
    Spent,
}

/// Who uses the second part of a roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// An ally on the track.
    Ally,
    /// The same pawn, for anything.
    Itself,
}

/// What a power does. The target, if it has any, is picked first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    // To the roll.
    /// The player says what it is, instead of rolling.
    ChooseRoll,
    /// This many points are banked instead of rolling.
    BankInstead(u32),
    /// It is rolled again, for the pawn only or not.
    Reroll {
        own: bool,
    },
    /// It is its opposite face.
    Flip,
    /// Another one is added. Over this, both are lost.
    AddRoll(u32),
    Split(Rest),
    /// It is used again for another kind of action.
    UseTwice,
    /// The key is passed to an ally chosen before rolling.
    PassBlind,
    /// More rolls.
    AddRolls(usize),
    /// One more, at any time.
    BuyRoll,
    /// The team plays again after this turn.
    ExtraTurn,
    /// The turn ends without a roll, and nobody captures the team.
    TimeOut,

    // To the places of its team.
    /// It swaps places with the target, ally or foe.
    Swap,
    SwapWithCarrier,
    /// It goes to the target's square.
    JumpTo,
    /// It goes half a lap ahead.
    JumpAcross,
    /// It moves up to this many squares, for its price each.
    BuySteps(u32),
    /// It moves back and banks the same roll.
    BackAndBank,
    MoveAllies(i64),
    /// Its barrier moves one square.
    MoveBarrier,
    /// Nobody captures it.
    ShieldSelf,
    /// It blocks like a barrier.
    Wall,

    // To foes.
    /// It goes back as much as the roll.
    PushByRoll,
    Push(i64),
    PushAll(i64),
    SendToStart,
    SendHome,
    /// A die sends the target home from this number on, or else the pawn.
    GambleShot(u32),
    SwapFoes,
    /// It does not move on its next turn.
    Stun,
    /// Its next move goes back.
    Confuse,
    /// A team skips its next turn.
    Bench,
    /// The next 6 of a team is something else: see [`Rule::Hex`].
    Hex,
    /// The next key of a team costs more.
    RaiseCost(u32),
    /// No other team can bank.
    BanBanks,

    // To points and the key.
    /// Up to this many points come from a foe.
    TakePoints(u32),
    /// The target gets this many points.
    GivePoints(u32),
    /// The next key costs this.
    LowerCost(u32),
    ChoosePenPal,
    /// It destroys the key, for this many points.
    DestroyKey(u32),
    /// The key comes to it.
    CallKey,
    /// The carrier passes it the key as with this roll.
    CallPass(u32),
    /// It passes the key with a bonus.
    PassBonus,
    /// It passes the key to an empty safe square.
    PassToSquare,

    // Markers.
    /// It leaves the key on its square.
    DropKey,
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

    // To abilities.
    /// It has the target's until the end of the turn.
    Borrow {
        once_per_game: bool,
    },
    /// Two pawns of its team swap theirs.
    SwapTeamKits,
    Disarm,
    /// It swaps its ability for one that nobody has.
    Shift,
    /// The target can use its abilities for once per game again.
    Recharge,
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

    // To a pawn that stops on it. Those go once they are used.
    /// The same, with the key.
    Key,
    /// A lone foe goes home.
    Snare,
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
    /// Any pawn loses its points.
    Fire,
    /// Its team rolls again.
    Roll,
    /// Its team cannot be captured.
    Shield,
    /// Its team builds the key there with this many points.
    KeyCost(u32),
    /// No pass goes past it.
    Fog,

    // To a pawn of its team.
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

use Cost::{BeforeRoll, Bonus, ChangesRoll, Free, Roll};
use Side::{Allies, Both, Foes, Team};
use When::*;

/// What every ability does, by its name in `abilities.txt`.
#[rustfmt::skip]
pub(super) static ABILITIES: &[(&str, Parts)] = &[
    // Leaving Home
    ("Side Door", changes(&[on(Rule::ExitToSafe).reach(20)])),
    ("Doorstep Ambush", changes(&[on(Rule::ExitAmbush).reach(6)])),
    ("Ignition", changes(&[on(Rule::ExitPoints).n(10).when(&[TeamKeyless])])),
    ("Changing Places", changes(&[on(Rule::ExitSwap)])),
    ("Five's Echo", changes(&[on(Rule::ExitMovesIt).n(10)])),
    ("Bail", changes(&[on(Rule::ExitEachTurn)])),
    ("Starter's Gun", changes(&[on(Rule::ExitRolls).n(3)])),
    ("Rally Cry", changes(&[on(Rule::ExitMovesAllies).n(6)])),

    // Moving on the Main Track
    ("Reverse Gear", changes(&[on(Rule::MoveBack)])),
    ("Split Step", power(can(ChangesRoll, Deed::Split(Rest::Ally)).rolls(Rolls::AtLeast(2)))),
    ("Ferry", changes(&[on(Rule::Ferry)])),
    ("Safe Hop", changes(&[on(Rule::HopToSafe).n(1)])),
    ("Herder", power(can(Roll, Deed::PushByRoll).on(Foes(6), &[Fit::Lone, Fit::Unloaded]))),
    ("Rendezvous", changes(&[on(Rule::StopOnMeeting)])),
    ("Magnet", changes(&[on(Rule::AttractAlly).reach(3)])),
    ("Relay Run", changes(&[on(Rule::RelayMove)])),
    ("Leapfrog", changes(&[on(Rule::SkipAllies)])),
    ("Portal", changes(&[on(Rule::Portal).when(&[NotCarrier])])),
    ("Sprinter", changes(&[on(Rule::DoubleStride).when(&[Unloaded])])),
    ("Teleporter", power(can(Free, Deed::Swap).on(Foes(ANY), &[]))),
    ("Rocket", changes(&[on(Rule::RollAs).n(20)])),
    ("Tortoise", changes(&[on(Rule::HalfStride), on(Rule::Guard).when(&[Unloaded])])),
    ("Push Your Luck", changes(&[on(Rule::PushLuck).n(2)])),
    ("Confuse", power(can(Free, Deed::Confuse).on(Foes(ANY), &[]))),
    ("Snag", changes(&[on(Rule::StopFirstPast)])),
    ("Stepping Stone", changes(&[on(Rule::StridePast).n(2)])),

    // Rolls, Sixes and Actions
    ("Long Six", changes(&[on(Rule::SixAs).n(12), on(Rule::SixAsEndsRolls)])),
    ("Golden Six", changes(&[on(Rule::BankSix).n(9), on(Rule::NoSixMoves)])),
    ("Half and Half", power(can(ChangesRoll, Deed::Split(Rest::Itself)).rolls(Rolls::AtLeast(2)))),
    ("Second Chance", power(can(ChangesRoll, Deed::Reroll { own: true }))),
    ("Double or Nothing", power(can(Roll, Deed::AddRoll(7)))),
    ("Mirror", power(can(ChangesRoll, Deed::Flip).rolls(Rolls::AtMost(6)))),
    ("Hat-trick", changes(&[on(Rule::HatTrick).n(10)])),
    ("Six Swap", power(can(Roll, Deed::Swap).rolls(Rolls::Only(AGAIN_ROLL)).when(&[NotCarrier])
        .on(Allies(ANY), &[Fit::NotCarrier]))),
    ("Halo", changes(&[on(Rule::ShieldOnSix).when(&[NotCarrier])])),
    ("Overheat", changes(&[on(Rule::BankOnSix).n(6)])),
    ("Wildcard", power(can(BeforeRoll, Deed::ChooseRoll))),
    ("Meditate", power(can(BeforeRoll, Deed::BankInstead(4)).when(&[TurnStart]))),
    ("Encore", changes(&[on(Rule::UseRollTwice)]).power(can(ChangesRoll, Deed::UseTwice))),
    ("Extra Time", power(can(Free, Deed::ExtraTurn).place(Place::Anywhere).when(&[NotBetweenRolls]))),
    ("Benched", power(can(Free, Deed::Bench).place(Place::Anywhere).when(&[NotBetweenRolls]))),
    ("Hex", changes(&[on(Rule::Hex).n(1)])
        .power(can(Free, Deed::Hex).place(Place::Anywhere).when(&[NotBetweenRolls]))),

    // Acting on Foes' Turns
    ("Interrupt", changes(&[on(Rule::RollOnFoeTurn)])),
    ("Tithe", changes(&[on(Rule::TitheBank).n(1).reach(6).when(&[TeamKeyless])])),
    ("Panic Pass", changes(&[on(Rule::PassOnCapture)])),
    ("Jinx", changes(&[on(Rule::RerollCapture)])),
    ("Shield Wall", changes(&[on(Rule::JoinToProtect).reach(2).when(&[NotCarrier])])),
    ("Stand In", changes(&[on(Rule::StandIn).reach(2)])),
    ("Stop the Clock", changes(&[on(Rule::EndFoeTurn)])),
    ("Prophet", changes(&[on(Rule::GuessRoll).n(6)])),
    ("Emergency Exit", changes(&[on(Rule::FleeOnFoeTurn)])),
    ("Overrule", changes(&[on(Rule::ChooseRollUser)])),

    // Capturing
    ("Backstab", changes(&[on(Rule::CaptureBack)])),
    ("Ambush", changes(&[on(Rule::Ambush)])),
    ("Point Thief", changes(&[on(Rule::StealPoints).n(5).when(&[TeamKeyless])])),
    ("Snare", changes(&[on(Rule::MarkBeside)]).marker(Marker::Snare)),
    ("Double Strike", changes(&[on(Rule::CaptureNext)])),
    ("Keyhunter", changes(&[on(Rule::CaptureCarrierPast).reach(6)])),
    ("Pincer", changes(&[on(Rule::Pincer)])),
    ("Hunter's Mark", changes(&[on(Rule::MarkPrey)])),
    ("Aftershock", changes(&[on(Rule::CaptureDrains).n(2).reach(3)])),
    ("Trampler", changes(&[on(Rule::CapturePast)])),
    ("Shock", changes(&[on(Rule::CaptureBansBank)])),
    ("Triumph", changes(&[on(Rule::ShieldOnCapture).when(&[NotCarrier])])),
    ("Tag Team", changes(&[on(Rule::MoveOnCapture).n(5)])),
    ("Plunder", changes(&[on(Rule::CapturePushes).n(5)])),
    ("Exile", power(can(Free, Deed::SendToStart).on(Foes(ANY), &[Fit::Lone, Fit::Unloaded, Fit::OffStart]))),
    ("Gamble Shot", power(can(Free, Deed::GambleShot(5)).on(Foes(3), &[Fit::Lone, Fit::Unshielded]))),

    // Capture and Home Bonuses
    ("Split Bounty", changes(&[on(Rule::SplitBonus)])),
    ("Banked Bounty", changes(&[on(Rule::BankBonus).n(5)])),
    ("Bounty Pass", power(can(Bonus, Deed::PassBonus).when(&[Carrier]))),
    ("Setback", power(can(Bonus, Deed::Push(20)).rolls(Rolls::AtLeast(20)).on(Foes(ANY), &[Fit::Lone]))),
    ("Speed Trap", changes(&[on(Rule::StopBonus)])),
    ("Hero's Welcome", changes(&[on(Rule::GoalBonus).n(20)])),
    ("Nemesis", changes(&[on(Rule::NemesisBonus).n(40)])),
    ("Open Road", changes(&[on(Rule::BonusPassBarriers)])),
    ("Top-up", changes(&[on(Rule::BonusDie)])),
    ("Skimmer", changes(&[on(Rule::SkimBonus).n(5).reach(6)])),
    ("Bonus Ban", changes(&[on(Rule::BanBonus).reach(6)])),
    ("Double Bonus", changes(&[on(Rule::DoubleBonus)])),
    ("Bonus Spin", changes(&[on(Rule::RollOnBonus)])),
    ("Puppeteer", changes(&[on(Rule::PickBonusUser)])),
    ("Exchange", power(can(Bonus, Deed::AddRolls(2)).rolls(Rolls::AtLeast(20)))),
    ("High Roller", changes(&[on(Rule::GambleBonus).n(40)])),

    // Getting Captured
    ("Soft Landing", changes(&[on(Rule::SoftLanding)])),
    ("Last Gift", changes(&[on(Rule::DonateOnCapture).reach(6)])),
    ("Retribution", changes(&[on(Rule::Retribution)])),
    ("Phantom", changes(&[on(Rule::ExitWhereLost)])),
    ("Shrapnel", changes(&[on(Rule::DrainCaptor)])),
    ("Fair Trade", changes(&[on(Rule::MoveOnLoss).n(10)])),
    ("Return Address", changes(&[on(Rule::ReturnCaptor)])),
    ("Duelist", changes(&[on(Rule::DuelCaptor).when(&[NotCarrier])])),
    ("Tough", changes(&[on(Rule::Tough)])),
    ("Guardian Angel", changes(&[on(Rule::ReturnCaptured)])),
    ("Mercy Rule", changes(&[on(Rule::GuardFromLeaders).n(2)])),
    ("Guard Stance", changes(&[on(Rule::ShieldIdle).when(&[Unloaded])])),
    ("Stand Down", changes(&[on(Rule::StopCapture)])),

    // Safe Squares
    ("Squatter", changes(&[on(Rule::BanStopOnSafe)])),
    ("Pocket Safe", changes(&[on(Rule::SafeBeside).when(&[NotCarrier])])),
    ("Haven", changes(&[on(Rule::GuardBeside).when(&[OnSafe])])),
    ("Mark the Spot", power(can(Free, Deed::MarkPlain(2))).marker(Marker::Safe)),
    ("Fault Line", power(can(Free, Deed::MarkSafeForTurn(6))).marker(Marker::Unsafe)),
    ("Safe Cracker", changes(&[on(Rule::CaptureOnSafe)])),
    ("Trapper", power(can(Free, Deed::MarkSafe(ANY))).marker(Marker::Thief)),
    ("Lucky Landing", changes(&[on(Rule::RollOnSafe)])),
    ("Bouncer", changes(&[on(Rule::HoldOnSafe).n(4)])),

    // Barriers
    ("Dissolve", changes(&[on(Rule::BreakBarrier).reach(6)])),
    ("Lone Wall", power(can(Roll, Deed::Wall).when(&[NotCarrier]))),
    ("Wedge", changes(&[on(Rule::SplitBarrier)])),
    ("Long Barrier", changes(&[on(Rule::LongBarrier)])),
    ("Toll Gate", changes(&[on(Rule::BarrierToll).n(2)])),
    ("Creeping Wall", power(can(Free, Deed::MoveBarrier))),
    ("Ghost", changes(&[on(Rule::PassBarriers)])),

    // Banking Points
    ("Fuel", power(can(Free, Deed::BuySteps(3)).price(2))),
    ("Interference", changes(&[on(Rule::BanBankNear).reach(2)])),
    ("Split Bank", changes(&[on(Rule::BankSplit).n(2)])),
    ("Armor Plating", changes(&[on(Rule::PayCaptor).n(6).when(&[NotCarrier])])),
    ("Capital Gains", changes(&[on(Rule::CaptureDoubles)])),
    ("Salvager", changes(&[on(Rule::SalvagePoints).n(5).reach(3)])),
    ("Double Banker", changes(&[on(Rule::BankTimes).n(2), on(Rule::PointsCap).n(10)])),
    ("Deposit Guard", changes(&[on(Rule::ShieldAfterBank).when(&[NotCarrier])])),
    ("Fallback", power(can(Roll, Deed::BackAndBank))),
    ("Mutual Fund", changes(&[on(Rule::BankElsewhere).n(1)])),
    ("All In", changes(&[on(Rule::BankTimes).n(3), on(Rule::LoseOnOne)])),
    ("Parlay", changes(&[on(Rule::BankAgain).n(2)])),

    // The Cap and Forging the Key
    ("Overflow Sprint", changes(&[on(Rule::MoveOverflow)])),
    ("Forge Anywhere", changes(&[on(Rule::GiveOnKey).reach(3)])),
    ("Personal Key", changes(&[on(Rule::KeyCost).n(12), on(Rule::KeepKey)])),
    ("Forge Leap", changes(&[on(Rule::SafeOnKey).reach(6)])),
    ("Hot Start", changes(&[on(Rule::RollOnKey)])),
    ("Trophy Key", changes(&[on(Rule::ForgeOnCapture).n(10).when(&[TeamKeyless])])),
    ("Sabotage", power(can(Free, Deed::RaiseCost(3)))),
    ("Final Key", changes(&[on(Rule::TeamKeyCost).n(8).when(&[OneLeft])])),

    // One Key per Team
    ("Discard", power(can(Free, Deed::DestroyKey(8)).when(&[Carrier, TurnStart]))),
    ("Twin Key", changes(&[on(Rule::TwinKey).n(20)])),
    ("Bursar", changes(&[on(Rule::BankBesideKey).n(5)])),

    // Donating and Handing Over
    ("Windfall", changes(&[on(Rule::DoubleGift)])),
    ("Pen Pal", changes(&[on(Rule::PenPal)])
        .power(can(Free, Deed::ChoosePenPal).on(Allies(ANY), &[]).unlimited())),
    ("Running Handoff", changes(&[on(Rule::HandKeyPassing).when(&[Carrier])])),
    ("Handoff Shield", changes(&[on(Rule::ShieldOnHandOver)])),
    ("Dead Drop", power(can(Free, Deed::DropKey).when(&[Carrier])).marker(Marker::Key)),
    ("Baton", changes(&[on(Rule::RollOnHandOver)])),
    ("Homing Key", power(can(Free, Deed::CallKey).when(&[AllyCarrier]))),
    ("Care Package", power(can(Free, Deed::GivePoints(5)).when(&[TeamKeyless]).on(Allies(ANY), &[]))),

    // The Exposed Carrier
    ("Heavy Key", changes(&[on(Rule::StrideCap).n(4).when(&[Carrier]), on(Rule::SafeWithKey)])),
    ("Carrier Wall", changes(&[on(Rule::CarrierWall)])),
    ("Bodyguard", changes(&[on(Rule::Bodyguard)])),
    ("Glass Key", changes(&[on(Rule::Stride).n(2).when(&[Carrier]), on(Rule::PreyBonus).n(30)])),
    ("Blink", power(can(Roll, Deed::JumpTo).when(&[Carrier]).on(Allies(12), &[Fit::Lone]))),
    ("Avenger", changes(&[on(Rule::Avenger).reach(6)])),
    ("Burdened", changes(&[
        on(Rule::Stride).n(-1).when(&[Carrier]),
        on(Rule::GuardFromRolls).n(5).when(&[Carrier]),
    ])),
    ("Key Shuffle", power(can(Free, Deed::SwapWithCarrier).when(&[AllyCarrier]))),

    // Destroyed Keys
    ("Salvage", changes(&[on(Rule::PointsOnLostKey).n(5)])),
    ("Last Breath", changes(&[on(Rule::SaveKeyOnCapture).reach(2)])),
    ("Boomerang", changes(&[on(Rule::ReturnLostKey)])),
    ("Second Forge", changes(&[on(Rule::KeyCostAfterLoss).n(12)])),
    ("Self-Destruct", changes(&[on(Rule::BreakKey)])),
    ("Backup Key", changes(&[on(Rule::BackupKey)])),

    // Passing: Cost and Timing
    ("Hot Hands", changes(&[on(Rule::PassOnKey)])),
    ("Follow Through", changes(&[on(Rule::FollowPass)])),
    ("Open Hands", power(can(Free, Deed::CallPass(3)).when(&[AllyCarrier]))),
    ("Safe Hands", changes(&[on(Rule::ShieldOnCatch)])),
    ("Tempo", changes(&[on(Rule::RollOnPass)])),

    // Passing: Range and Target
    ("Drop Zone", power(can(Roll, Deed::PassToSquare).when(&[Carrier])).marker(Marker::Key)),
    ("Relay", changes(&[on(Rule::RelayPass)])),
    ("Hail Mary", changes(&[on(Rule::PassAnywhere)])),
    ("Big Throw", changes(&[on(Rule::PassTimes).n(2)])),

    // Duels
    ("Steady Nerve", changes(&[on(Rule::RerollDuel)])),
    ("Ghost Pass", changes(&[on(Rule::SkipFirstDuel)])),
    ("Thunderbolt", changes(&[on(Rule::StrikeDuelLoser)])),
    ("Punisher", changes(&[on(Rule::StrikeInterceptor)])),
    ("Blind Throw", changes(&[on(Rule::SkipDuels)])
        .power(can(BeforeRoll, Deed::PassBlind).when(&[Carrier]))),

    // Intercepting Foe Passes
    ("Wide Watch", changes(&[on(Rule::WatchPasses).reach(1)])),
    ("Heavy Presence", changes(&[on(Rule::DuelTwice)])),
    ("Fixed Guard", changes(&[on(Rule::FixDuel).n(4)])),
    ("Key Thief", changes(&[on(Rule::PointsOnStop).n(5)])),
    ("Pick-Six", changes(&[on(Rule::StrikeReceiver), on(Rule::TeamMoveOnStop).n(20)])),
    ("Rattled", changes(&[on(Rule::StopBansPass)])),
    ("Cutoff", changes(&[on(Rule::BanPassAcross)])),
    ("Smoke", changes(&[on(Rule::BanPassFrom).reach(3)])),

    // The Hallway Gate
    ("Gatecrasher", changes(&[on(Rule::BlockGate)])),
    ("Gate Warden", changes(&[on(Rule::GateDuel).reach(6)])),
    ("Encore Entry", changes(&[on(Rule::RollOnEntry)])),
    ("Grand Entrance", changes(&[on(Rule::MoveOnOwnEntry).n(10)])),
    ("Next in Line", changes(&[on(Rule::GateOnEntry)])),
    ("Door Jam", changes(&[on(Rule::ShutGateOnKey)])),

    // The Hallway and Reaching Home
    ("Hallway Hop", changes(&[on(Rule::GoalOnSix)])),
    ("Homecoming Gift", changes(&[on(Rule::PointsAtGoal).n(5).when(&[TeamKeyless])])),
    ("Homecoming Guard", changes(&[on(Rule::ShieldAtGoal)])),
    ("Homecoming Roll", changes(&[on(Rule::RollAtGoal)])),
    ("Pension", changes(&[on(Rule::TurnPointsForAlly).n(1).when(&[TeamKeyless])])),
    ("Parting Shot", changes(&[on(Rule::PushAtGoal).n(5)])),
    ("Pioneer", changes(&[on(Rule::OvershootGoal)])),

    // Points and Loaded Pawns
    ("Weighted Wall", changes(&[on(Rule::WallAlone).when(&[PointsBetween(10, 14)])])),
    ("Buy a Roll", power(can(Free, Deed::BuyRoll).price(5))),
    ("Bought Shelter", power(can(Free, Deed::ShieldSelf).price(3).when(&[Unshielded]))),
    ("Hush Money", power(can(Free, Deed::Stun).price(4).on(Foes(6), &[Fit::Lone]))),
    ("Contract", power(can(Free, Deed::SendHome).price(5)
        .on(Foes(ANY), &[Fit::Lone, Fit::Ahead(1), Fit::Unshielded]))),
    ("Second Opinion", changes(&[on(Rule::RerollFoe).n(3)])),
    ("Down Payment", power(can(Free, Deed::LowerCost(10)).price(4))),
    ("Spoilsport", changes(&[on(Rule::CancelSix).n(3)])),
    ("Shakedown", power(can(Roll, Deed::TakePoints(3)).on(Foes(6), &[Fit::HasPoints]))),
    ("Greed Trap", changes(&[on(Rule::LoadedTrap)])),
    ("Jackpot", changes(&[on(Rule::RollAtPoints).n(10)])),
    ("Treasure Map", power(can(Free, Deed::MarkSafeOnce(12)).when(&[TeamKeyless]).unlimited())
        .marker(Marker::Treasure { points: 3, reach: 12 })),
    ("Bank Holiday", power(can(Free, Deed::BanBanks))),
    ("Customs", changes(&[on(Rule::TollPoints).n(2)])),

    // Position, Company and Timing
    ("Chain Link", changes(&[on(Rule::GiveBeside)])),
    ("Sole Survivor", changes(&[on(Rule::BankTimes).n(2).when(&[OnlyOne])])),
    ("Party Crasher", changes(&[on(Rule::CatchExits)])),
    ("Wake-Up Call", changes(&[on(Rule::TurnPoints).n(1).when(&[OnSafe])])),
    ("Retrace", changes(&[on(Rule::Retrace)])),
    ("Overtime", changes(&[on(Rule::CaptureRoll)])),
    ("Time Out", power(can(BeforeRoll, Deed::TimeOut).place(Place::Anywhere).when(&[TurnStart]))),
    ("Shadow Escort", changes(&[on(Rule::FollowCarrier)])),
    ("Mirror Image", power(can(Free, Deed::JumpAcross).when(&[NotCarrier]))),
    ("Sniper", power(can(Roll, Deed::SendHome)
        .on(Foes(ANY), &[Fit::Lone, Fit::AtRoll, Fit::OffSafe, Fit::Unshielded]))),
    ("Rubber Band", changes(&[on(Rule::Stride).n(2).when(&[Rear])])),
    ("Formation", changes(&[on(Rule::FormationStride).n(1).reach(6)])),
    ("Reunion", changes(&[on(Rule::RollOnMeeting)])),
    ("Charge", power(can(Free, Deed::MoveAllies(3)))),
    ("Shield Line", changes(&[on(Rule::Guard).when(&[NotCarrier, InLine]), on(Rule::GuardLine).when(&[InLine])])),
    ("Repel", changes(&[on(Rule::BanStopBeside)])),
    ("Scramble", power(can(Free, Deed::SwapFoes))),
    ("Equalizer", power(can(Free, Deed::PushAll(3)).when(&[LastTeam]))),

    // Board Markers
    ("Wormhole", power(can(Roll, Deed::MarkEmpty(2))).marker(Marker::Wormhole)),
    ("Mile Marker", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Mile(1))),
    ("Bonfire", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Fire)),
    ("Altar", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::KeyCost(12))),
    ("Fountain", power(can(Roll, Deed::MarkEmpty(1)).unlimited()).marker(Marker::Roll)),
    ("Fog Bank", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Fog)),
    ("Tent", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Shield)),
    ("Net", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Net)),
    ("Catapult", power(can(Roll, Deed::MarkEmpty(1))).marker(Marker::Double)),

    // Setup, the Draft and Abilities
    ("Double Pick", changes(&[on(Rule::PickAgain)])),
    ("Veto", changes(&[on(Rule::BanAbility)])),
    ("Garrison", changes(&[on(Rule::StartOut)])),
    ("Starter Key", changes(&[on(Rule::FirstKeyCost).n(10)])),
    ("Spare Pick", changes(&[on(Rule::SparePick)])),
    ("Mimic", power(can(Free, Deed::Borrow { once_per_game: false }).on(Both(6), &[Fit::HasLendable]))),
    ("Apprentice", changes(&[on(Rule::CopyAlly)])),
    ("Shapeshifter", power(can(Free, Deed::Shift).place(Place::Anywhere).when(&[NotBetweenRolls]))),
    ("Recharge", power(can(Free, Deed::Recharge).place(Place::Anywhere).on(Team, &[Fit::Spent]))),
    ("Absorb", changes(&[on(Rule::TakeAbility)])),
    ("Immune", changes(&[on(Rule::Immune)])),
    ("Juggler", power(can(Free, Deed::SwapTeamKits).place(Place::Anywhere).when(&[NotBetweenRolls]))),
    ("Bequest", changes(&[on(Rule::Bequest)])),
    ("Curse", changes(&[on(Rule::MuteCaptor)])),
    ("Disarm", power(can(Free, Deed::Disarm).on(Foes(ANY), &[Fit::HasAbility]))),
    ("Dazzle", changes(&[on(Rule::Dazzle)])),
];
