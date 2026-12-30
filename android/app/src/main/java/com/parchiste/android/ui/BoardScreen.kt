package com.parchiste.android.ui

import android.widget.Toast
import androidx.activity.compose.BackHandler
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
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.parchiste.android.MatchState
import com.parchiste.android.MatchViewModel
import com.parchiste.android.MovingPawns

/** The [match] that is open, as its [state] says. */
@Composable
fun BoardScreen(state: MatchState, match: MatchViewModel) {
    BackHandler(onBack = match::leave)

    val context = LocalContext.current
    LaunchedEffect(match) {
        match.messages.collect { Toast.makeText(context, it, Toast.LENGTH_SHORT).show() }
    }
    // The match waits while the app is in the background.
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(match, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { match.playOn() }
    }

    Surface(modifier = Modifier.fillMaxSize()) {
        when (state) {
            is MatchState.Closed -> {}
            is MatchState.Loading -> Box(contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            is MatchState.Playing -> Match(state, match)
            is MatchState.Failed -> Failure(state.message, onBack = match::close)
        }
    }
}

@Composable
private fun Match(state: MatchState.Playing, match: MatchViewModel) {
    var showAbilities by remember { mutableStateOf(false) }
    val view = state.view
    val shown = state.shown

    Column {
        DiceResult(shown)
        ZoomableBoard(
            image = state.board,
            pawns = view.pawns,
            target = view.target,
            tokens = view.tokens,
            squares = if (state.moving == null) view.squares else emptyList(),
            moving = state.moving,
            elapsed = elapsedOf(state.moving, match::movesShown),
            onPawn = match::clickPawn,
            onSquare = match::act,
            modifier = Modifier.weight(1f),
        )
        DiceBar(
            view = shown,
            onAction = match::act,
            onAbilities = { showAbilities = true },
            saveButton = { SaveButton(match::save) },
            infoButton = { MatchInfoButton(state.info) },
        )
    }
    // Over the board, which keeps its zoom.
    if (state.picking) {
        view.draft?.let { AbilityScreen(it, state.abilities, match) }
    } else if (showAbilities) {
        MatchAbilitiesScreen(view.pawns, state.abilities) { showAbilities = false }
    }
    state.question?.let { QuestionDialog(it, match::answer) }
}

/**
 * How many milliseconds ago the [moving] pawns started, to read while drawing.
 * It calls [onShown] when they have all arrived.
 */
@Composable
private fun elapsedOf(moving: MovingPawns?, onShown: (MovingPawns) -> Unit): () -> Float {
    val elapsed = remember(moving) { Animatable(0f) }
    LaunchedEffect(moving) {
        if (moving != null) {
            elapsed.animateTo(
                moving.durationMs.toFloat(),
                tween(moving.durationMs, easing = LinearEasing),
            )
            onShown(moving)
        }
    }
    return { elapsed.value }
}

@Composable
fun SaveButton(onSave: () -> Unit) {
    OutlinedButton(onClick = onSave) { Text("Save match") }
}

/** Why the match could not be opened. */
@Composable
private fun Failure(message: String, onBack: () -> Unit) {
    Column(
        modifier = Modifier
            .padding(16.dp)
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            text = message,
            color = MaterialTheme.colorScheme.error,
            style = MaterialTheme.typography.bodyLarge,
        )
        Button(onClick = onBack) { Text("Back") }
    }
}
