package com.parchiste.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import uniffi.parchiste.GameView

/** Whose turn it is and the last roll, in the middle of the top of the screen. */
@Composable
fun DiceResult(view: GameView) {
    // The dot has a space as wide on the other side, so the number is centred.
    Row(
        modifier = Modifier.fillMaxWidth().statusBarsPadding(),
        horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(24.dp).background(parseColor(view.turnColor), CircleShape))
        Text(
            text = view.roll?.toString() ?: "–",
            style = MaterialTheme.typography.headlineMedium,
        )
        Spacer(Modifier.size(24.dp))
    }
}

/**
 * What to do next and the buttons to do it, as wide as the screen. Below, always
 * in the same place: the button that calls [onAbilities], [saveButton] and
 * [infoButton].
 */
@Composable
fun DiceBar(
    view: GameView,
    onAction: (String) -> Unit,
    onAbilities: () -> Unit,
    saveButton: @Composable () -> Unit,
    infoButton: @Composable () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(8.dp),
    ) {
        Status(view, onAction)
        EqualWidthRow(Modifier.fillMaxWidth()) {
            OutlinedButton(onClick = onAbilities) { Text("Pawn abilities") }
            saveButton()
            infoButton()
        }
    }
}

@Composable
private fun Status(view: GameView, onAction: (String) -> Unit) {
    // As tall as a button even without actions, so the board keeps its size.
    BoxWithConstraints(Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        // A long message leaves half of the row to the actions, which take all
        // that it does not use.
        val messageWidth = if (view.actions.isEmpty()) maxWidth else maxWidth / 2
        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (view.message.isNotEmpty()) {
                Text(text = view.message, modifier = Modifier.widthIn(max = messageWidth))
            }
            if (view.actions.isNotEmpty()) {
                Row(
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    view.actions.forEach { action ->
                        Button(onClick = { onAction(action.id) }) { Text(action.label) }
                    }
                }
            }
        }
    }
}

/**
 * A row where everything is as wide as its widest element, with the same space
 * between them and at both ends.
 */
@Composable
private fun EqualWidthRow(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Layout(content, modifier) { measurables, constraints ->
        val count = measurables.size
        val width = measurables
            .maxOf { it.maxIntrinsicWidth(constraints.maxHeight) }
            .coerceAtMost(constraints.maxWidth / count)
        val placeables = measurables.map {
            it.measure(Constraints(minWidth = width, maxWidth = width))
        }
        val height = placeables.maxOf { it.height }
        val gap = (constraints.maxWidth - width * count) / (count + 1)
        layout(constraints.maxWidth, height) {
            placeables.forEachIndexed { i, placeable ->
                placeable.placeRelative(gap + i * (width + gap), (height - placeable.height) / 2)
            }
        }
    }
}
