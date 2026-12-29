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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.parchiste.android.abilities
import uniffi.parchiste.GameView
import uniffi.parchiste.PawnView

/**
 * Whose turn it is, the last roll, what to do next and the buttons to do it.
 * [saveButton] goes next to the one that shows the abilities, and [infoButton]
 * before those of the actions, always in the same place.
 */
@Composable
fun DiceBar(
    view: GameView,
    onAction: (UInt) -> Unit,
    saveButton: @Composable () -> Unit,
    infoButton: @Composable () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(8.dp),
    ) {
        Status(view, saveButton)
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
private fun Status(view: GameView, saveButton: @Composable () -> Unit) {
    var showAbilities by remember { mutableStateOf(false) }
    if (showAbilities) AbilityDialog(view.pawns) { showAbilities = false }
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
        TextButton(onClick = { showAbilities = true }) { Text("Abilities") }
        saveButton()
    }
}

/** What every pawn's abilities do. */
@Composable
private fun AbilityDialog(pawns: List<PawnView>, onClose: () -> Unit) {
    AlertDialog(
        onDismissRequest = onClose,
        confirmButton = { TextButton(onClick = onClose) { Text("Close") } },
        title = { Text("Abilities") },
        text = {
            LazyColumn {
                items(pawns, key = { it.id.toInt() }) { pawn ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            Modifier.size(28.dp).background(parseColor(pawn.color), CircleShape),
                            contentAlignment = Alignment.Center,
                        ) { Text(pawn.number.toString(), color = parseColor(pawn.numberColor)) }
                        Column {
                            pawn.abilities.mapNotNull { abilities[it] }.forEach { AbilityRow(it) }
                            if (pawn.abilities.isEmpty()) {
                                Text("None", Modifier.padding(8.dp))
                            }
                        }
                    }
                }
            }
        },
    )
}
