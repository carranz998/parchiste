package com.parchiste.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import uniffi.parchiste.Game
import uniffi.parchiste.GameView
import uniffi.parchiste.MatchInfo

/**
 * Shows what the key costs on this board and, when tapped, every variable of the
 * match. What it costs each team changes during the match, so it is read again
 * with every [view].
 */
@Composable
fun MatchInfoButton(game: Game, view: GameView) {
    var open by remember { mutableStateOf(false) }
    val info = remember(game, view) { game.info() }
    OutlinedButton(onClick = { open = true }) { Text("Key: ${info.keyPrice}") }
    if (open) MatchInfoDialog(info) { open = false }
}

@Composable
private fun MatchInfoDialog(info: MatchInfo, onClose: () -> Unit) {
    AlertDialog(
        onDismissRequest = onClose,
        confirmButton = { TextButton(onClick = onClose) { Text("Close") } },
        title = { Text("Match variables") },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                InfoRow("Key price", "${info.keyPrice} points")
                info.variables.forEach { InfoRow(it.name, it.value) }
                Text(
                    text = "Next key now, with abilities",
                    modifier = Modifier.padding(top = 8.dp),
                    style = MaterialTheme.typography.titleSmall,
                )
                Text(
                    text = "A pawn's own discount counts once it is on the track.",
                    style = MaterialTheme.typography.bodySmall,
                )
                info.teams.forEach { team ->
                    InfoRow("Player ${team.player}", team.price) {
                        Box(Modifier.size(16.dp).background(parseColor(team.color), CircleShape))
                    }
                }
            }
        },
    )
}

/** A name, after an [icon] if it has one, and its value at the other end. */
@Composable
private fun InfoRow(name: String, value: String, icon: @Composable () -> Unit = {}) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        icon()
        Text(name)
        Text(
            text = value,
            modifier = Modifier.weight(1f),
            color = MaterialTheme.colorScheme.onSurface,
            textAlign = TextAlign.End,
        )
    }
}
