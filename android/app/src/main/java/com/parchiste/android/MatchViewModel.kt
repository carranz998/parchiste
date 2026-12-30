package com.parchiste.android

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.parchiste.AbilityInfo
import uniffi.parchiste.BoardConfig
import uniffi.parchiste.GameInterface
import uniffi.parchiste.GameView
import uniffi.parchiste.MatchInfo
import uniffi.parchiste.PawnMove

/** Pawns on their way: their [moves], and the view [before] them. */
class MovingPawns(val moves: List<PawnMove>, val before: GameView) {
    val durationMs = moves.maxOf { it.delayMs + it.durationMs }.toInt()
}

/** What the players are asked about the match itself, before going on. */
enum class Question {
    /** Leave it, though it is not saved as it is now? */
    LEAVE,

    /** Save it, though another match is lost? */
    REPLACE_SAVED,
}

sealed interface MatchState {
    /** There is no match. */
    data object Closed : MatchState

    data object Loading : MatchState

    /** It could not be opened, and why. */
    data class Failed(val message: String) : MatchState

    data class Playing(
        val board: BoardImage,
        /** Every ability, by its name, with what it costs in this match. */
        val abilities: Map<String, AbilityInfo>,
        val view: GameView,
        val info: MatchInfo,
        /** The pawns that the last action moved, until they have been shown. */
        val moving: MovingPawns? = null,
        val question: Question? = null,
    ) : MatchState {
        /** true while an ability has to be picked before anything else. */
        val picking get() = view.draft != null && moving == null

        /** true while [MatchViewModel.playOn] has to do the next thing. */
        val goesOn get() = view.goesOn && moving == null

        /**
         * The turn, the roll and the actions to show. While a pawn moves: who
         * moved it, with their roll, and nothing to press.
         */
        val shown: GameView
            get() = moving?.before?.copy(
                turnColor = view.movingColor,
                roll = view.movingRoll,
                actions = emptyList(),
            ) ?: view
    }
}

/**
 * The match being played, if there is one. The screens show its [state] and tell
 * it what the players do.
 *
 * Its functions are for the main thread, and none makes it wait: everything
 * asked of the library, which can take long when it plays for a team, is done by
 * the [background] threads, one thing at a time and in order.
 */
class MatchViewModel(
    private val saved: SavedMatch,
    private val engine: Engine,
    background: CoroutineDispatcher = Dispatchers.Default,
) : ViewModel() {
    @OptIn(ExperimentalCoroutinesApi::class)
    private val worker = background.limitedParallelism(1)

    private val mutableState = MutableStateFlow<MatchState>(MatchState.Closed)
    val state: StateFlow<MatchState> = mutableState.asStateFlow()

    private val mutableMessages = Channel<String>(Channel.UNLIMITED)

    /** What to tell the players, once each. */
    val messages: Flow<String> = mutableMessages.receiveAsFlow()

    /** true if there is a match to [resume]. */
    val canResume get() = saved.exists

    /** What is done for the match that is open. It ends when it is closed. */
    private var work: CoroutineScope? = null

    /** The match that is open, once it has loaded. */
    private var game: GameInterface? = null

    /** The last action. Another cannot start until it is done. */
    private var acting: Job? = null

    private val playing get() = state.value as? MatchState.Playing

    // Opening and closing.

    /** Opens a new match, with the board drawn for a black background if [dark]. */
    fun start(config: BoardConfig, diceSides: UInt, automatic: List<UInt>, dark: Boolean) =
        open(dark) { engine.start(config, diceSides, automatic) }

    /** Opens the saved match. */
    fun resume(dark: Boolean) = open(dark) { saved.resume(engine::resume) }

    private fun open(dark: Boolean, open: () -> GameInterface) {
        close()
        mutableState.value = MatchState.Loading
        val scope = CoroutineScope(
            viewModelScope.coroutineContext + Job(viewModelScope.coroutineContext.job),
        )
        work = scope
        scope.launch {
            val (opened, state) = withContext(worker) { load(dark, open) }
            game = opened
            mutableState.value = state
        }
    }

    /**
     * Parameters that break the design rules, and saved matches that cannot be
     * read, come back as [MatchState.Failed], never as a crash.
     */
    private fun load(dark: Boolean, open: () -> GameInterface): Pair<GameInterface?, MatchState> =
        try {
            val game = open()
            game to MatchState.Playing(
                board = engine.draw(game.config(), dark),
                abilities = game.abilities().associateBy { it.name },
                view = game.view(),
                info = game.info(),
            )
        } catch (e: Exception) {
            null to MatchState.Failed(e.message ?: e.toString())
        } catch (e: OutOfMemoryError) {
            null to MatchState.Failed("The board is too large for this device's memory.")
        }

    /** Closes the match. What happened since it was last saved is lost. */
    fun close() {
        work?.cancel()
        work = null
        game = null
        mutableState.value = MatchState.Closed
    }

    /** Closes the match, after asking if something would be lost. */
    fun leave() {
        val state = playing ?: return close()
        // An ability that is picked in the middle of a match has to be picked:
        // going back would only leave the match.
        if (state.picking && state.view.draft?.inMatch == true) return
        withGame { game ->
            if (withContext(worker) { saved.isUpToDate(game) }) close() else ask(Question.LEAVE)
        }
    }

    // Saving.

    /** Saves the match as it is now, after asking if another one would be lost. */
    fun save() {
        withGame { game ->
            if (withContext(worker) { saved.wouldReplace(game) }) {
                ask(Question.REPLACE_SAVED)
            } else {
                write(game)
            }
        }
    }

    private suspend fun write(game: GameInterface) {
        mutableMessages.send(withContext(worker) { saved.save(game) })
    }

    /** Answers the [MatchState.Playing.question]. */
    fun answer(yes: Boolean) {
        val question = playing?.question ?: return
        ask(null)
        if (yes) {
            when (question) {
                Question.LEAVE -> close()
                Question.REPLACE_SAVED -> withGame { write(it) }
            }
        }
    }

    private fun ask(question: Question?) = update { it.copy(question = question) }

    // Playing.

    fun clickPawn(pawn: UInt) = play { clickPawn(pawn) }

    /** Does an action, or chooses a square, by its id. */
    fun act(id: String) = play { act(id) }

    fun pickAbility(pawn: UInt, ability: String) = play { pickAbility(pawn, ability) }

    fun skipPick() = play { skipPick() }

    fun undoPick() = play { undoPick() }

    /** To call when the pawns that were [moving] have been shown on their way. */
    fun movesShown(moving: MovingPawns) =
        update { if (it.moving === moving) it.copy(moving = null) else it }

    /**
     * Rolls the dice, a moment after each turn starts, and does what the automatic
     * players do, one thing at a time. It never ends: cancel it while nobody can
     * see the match, and it waits there.
     */
    suspend fun playOn() {
        while (true) {
            val ready = state.first { it is MatchState.Playing && it.goesOn }
            delay((ready as MatchState.Playing).view.delayMs.toLong())
            // A player may have done something in the meantime.
            if (playing?.goesOn == true) {
                play { goOn() }
                acting?.join()
            }
        }
    }

    /** Plays an action, unless another is not done or a pawn is still on its way. */
    private fun play(action: GameInterface.() -> GameView) {
        if (acting?.isActive == true || playing?.moving != null) return
        acting = withGame { game ->
            val (view, info) = withContext(worker) { game.action() to game.info() }
            update { state ->
                val moving = view.moves.takeIf { it.isNotEmpty() }?.let { MovingPawns(it, state.view) }
                state.copy(view = view, info = info, moving = moving)
            }
        }
    }

    /** Does something with the match that is open, unless it is closed first. */
    private fun withGame(block: suspend (GameInterface) -> Unit): Job? {
        val game = game ?: return null
        return work?.launch { block(game) }
    }

    private fun update(change: (MatchState.Playing) -> MatchState.Playing) {
        playing?.let { mutableState.value = change(it) }
    }
}
