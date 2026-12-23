package com.parchiste.android.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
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
import androidx.compose.ui.unit.dp
import com.parchiste.android.BoardState
import com.parchiste.android.loadBoard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import uniffi.parchiste.BoardConfig
import uniffi.parchiste.GameView
import uniffi.parchiste.PawnMove
import uniffi.parchiste.rollDelayMs

/** A pawn on its way: its [move], how much of it is done, and the view [before] it. */
class MovingPawn(val move: PawnMove, val before: GameView) {
    /** From 0 to 1. */
    val progress = Animatable(0f)
}

@Composable
fun BoardScreen(config: BoardConfig, diceSides: UInt, onBack: () -> Unit) {
    val state by produceState<BoardState>(BoardState.Loading, config, diceSides) {
        value = withContext(Dispatchers.Default) { loadBoard(config, diceSides) }
    }

    Surface(modifier = Modifier.fillMaxSize()) {
        when (val s = state) {
            is BoardState.Loading -> Box(contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            is BoardState.Ready -> {
                var view by remember(s) { mutableStateOf(s.game.view()) }
                var moving by remember(s) { mutableStateOf<MovingPawn?>(null) }
                LaunchedEffect(moving) {
                    moving?.let {
                        it.progress.animateTo(1f, tween(it.move.durationMs.toInt(), easing = LinearEasing))
                        moving = null
                    }
                }

                /** Plays an action, unless a pawn is still on its way. */
                fun act(action: () -> GameView) {
                    if (moving != null) return
                    val before = view
                    view = action()
                    moving = view.moved?.let { MovingPawn(it, before) }
                }

                // The dice rolls by itself, a moment after each turn starts.
                LaunchedEffect(s) {
                    while (true) {
                        snapshotFlow { view.canRoll && moving == null }.first { it }
                        delay(rollDelayMs().toLong())
                        // There are no frames while the app is in the
                        // background, so the game waits there.
                        withFrameNanos { }
                        act { s.game.roll() }
                    }
                }

                Column {
                    ZoomableBoard(
                        image = s.image,
                        pawns = view.pawns,
                        target = view.target,
                        moving = moving,
                        onPawn = { pawn -> act { s.game.clickPawn(pawn) } },
                        modifier = Modifier.weight(1f),
                    )
                    DiceBar(
                        // While a pawn moves: the new roll, but still the
                        // player who rolled it.
                        view = moving?.before?.copy(roll = view.roll) ?: view,
                    )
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
