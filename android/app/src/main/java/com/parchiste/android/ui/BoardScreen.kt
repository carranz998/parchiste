package com.parchiste.android.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import android.app.Activity
import android.content.Intent
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.parchiste.android.AbilityActivity
import com.parchiste.android.AppTheme
import com.parchiste.android.BoardState
import com.parchiste.android.CurrentMatch
import com.parchiste.android.SavedMatch
import com.parchiste.android.abilities
import com.parchiste.android.loadBoard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import uniffi.parchiste.Game
import uniffi.parchiste.GameView
import uniffi.parchiste.PawnMove

/** Pawns on their way: their [moves], how long ago they started, and the view [before] them. */
class MovingPawns(val moves: List<PawnMove>, val before: GameView) {
    val durationMs = moves.maxOf { it.delayMs + it.durationMs }.toInt()

    /** Milliseconds, from 0 to [durationMs]. */
    val elapsed = Animatable(0f)
}

/** Plays the match that [open] starts or resumes. It is only saved with its button. */
@Composable
fun BoardScreen(open: () -> Game, onBack: () -> Unit) {
    val state by produceState<BoardState>(BoardState.Loading, open) {
        value = withContext(Dispatchers.Default) { loadBoard(AppTheme.dark, open) }
    }

    BackHandler(onBack = onBack)

    Surface(modifier = Modifier.fillMaxSize()) {
        when (val s = state) {
            is BoardState.Loading -> Box(contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            is BoardState.Ready -> {
                var view by remember(s) { mutableStateOf(s.game.view()) }
                var moving by remember(s) { mutableStateOf<MovingPawns?>(null) }
                var showAbilities by remember(s) { mutableStateOf(false) }
                var leaving by remember(s) { mutableStateOf(false) }
                BackHandler { if (SavedMatch.isUpToDate(s.game)) onBack() else leaving = true }
                if (leaving) LeaveDialog(onLeave = onBack, onCancel = { leaving = false })
                LaunchedEffect(moving) {
                    moving?.let {
                        it.elapsed.animateTo(
                            it.durationMs.toFloat(),
                            tween(it.durationMs, easing = LinearEasing),
                        )
                        moving = null
                    }
                }

                /** Plays an action, unless a pawn is still on its way. */
                fun act(action: () -> GameView) {
                    if (moving != null) return
                    val before = view
                    view = action()
                    moving = view.moves.takeIf { it.isNotEmpty() }?.let { MovingPawns(it, before) }
                }

                // Abilities are picked in an activity of their own: when the
                // match starts, and when one lets a player pick another.
                val context = LocalContext.current
                val picker = rememberLauncherForActivityResult(
                    ActivityResultContracts.StartActivityForResult(),
                ) { result ->
                    if (result.resultCode == Activity.RESULT_OK) view = s.game.view() else onBack()
                }
                val picking = view.draft != null && moving == null
                LaunchedEffect(s, picking) {
                    // Always, for the names of the abilities: a match that was
                    // loaded may have nothing to pick.
                    CurrentMatch.game = s.game
                    if (picking) {
                        picker.launch(Intent(context, AbilityActivity::class.java))
                    }
                }

                // The dice rolls by itself, a moment after each turn starts, and
                // the automatic players do one thing at a time.
                LaunchedEffect(s) {
                    while (true) {
                        snapshotFlow { view.goesOn && moving == null }.first { it }
                        delay(view.delayMs.toLong())
                        // There are no frames while the app is in the
                        // background, so the game waits there.
                        withFrameNanos { }
                        act { s.game.goOn() }
                    }
                }

                // While a pawn moves: who moved it, with their roll, and nothing
                // to press.
                val shown = moving?.before?.copy(
                    turnColor = view.movingColor,
                    roll = view.movingRoll,
                    actions = emptyList(),
                ) ?: view

                Column {
                    DiceResult(shown)
                    ZoomableBoard(
                        image = s.image,
                        pawns = view.pawns,
                        target = view.target,
                        tokens = view.tokens,
                        squares = if (moving == null) view.squares else emptyList(),
                        moving = moving,
                        onPawn = { pawn -> act { s.game.clickPawn(pawn) } },
                        onSquare = { square -> act { s.game.act(square) } },
                        modifier = Modifier.weight(1f),
                    )
                    DiceBar(
                        view = shown,
                        onAction = { action -> act { s.game.act(action) } },
                        onAbilities = { showAbilities = true },
                        saveButton = { SaveButton(s.game) },
                        infoButton = { MatchInfoButton(s.game, view) },
                    )
                }
                // Over the board, which keeps its zoom.
                if (showAbilities) {
                    MatchAbilitiesScreen(view.pawns, abilities) { showAbilities = false }
                }
            }
            is BoardState.Failed -> Column(
                modifier = Modifier
                    .padding(16.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Text(
                    text = s.message,
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodyLarge,
                )
                Button(onClick = onBack) { Text("Back") }
            }
        }
    }
}
