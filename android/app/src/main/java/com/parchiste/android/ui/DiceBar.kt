package com.parchiste.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import uniffi.parchiste.GameView

/**
 * Whose turn it is, the last roll, what to do next and the buttons to do it.
 * [saveButton] goes next to the one that calls [onAbilities], and [infoButton]
 * before those of the actions, always in the same place.
 */
@Composable
fun DiceBar(
    view: GameView,
    onAction: (UInt) -> Unit,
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
        Status(view, onAbilities, saveButton)
        // As tall as a button even when empty, so the board keeps its size.
        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            infoButton()
            Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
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

@Composable
private fun Status(view: GameView, onAbilities: () -> Unit, saveButton: @Composable () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(24.dp).background(parseColor(view.turnColor), CircleShape))
        Text(
            text = view.roll?.toString() ?: "–",
            style = MaterialTheme.typography.headlineMedium,
        )
        Text(text = view.message, modifier = Modifier.weight(1f, fill = false))
        TextButton(onClick = onAbilities) { Text("Abilities") }
        saveButton()
    }
}
