package com.parchiste.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import uniffi.parchiste.BoardConfig
import uniffi.parchiste.defaultBoardConfig
import uniffi.parchiste.defaultDiceSides
import uniffi.parchiste.playerColors

/**
 * Reads the form back into board parameters. A field that is not a number
 * keeps the default value; an empty start offset means "start at the entry".
 */
private fun BoardConfig.withForm(
    playerCount: String,
    pawnCount: String,
    trackLength: String,
    hallwayLength: String,
    goalIsCell: Boolean,
    safeGapPattern: String,
    safeAnchorDistance: String,
    startOffset: String,
): BoardConfig = copy(
    playerCount = playerCount.trim().toUIntOrNull() ?: this.playerCount,
    pawnCount = pawnCount.trim().toUIntOrNull() ?: this.pawnCount,
    trackLength = trackLength.trim().toUIntOrNull() ?: this.trackLength,
    hallwayLength = hallwayLength.trim().toUIntOrNull() ?: this.hallwayLength,
    goalIsCell = goalIsCell,
    safeGapPattern = safeGapPattern
        .split(",")
        .mapNotNull { it.trim().toUIntOrNull() }
        .ifEmpty { this.safeGapPattern },
    safeAnchorDistance = safeAnchorDistance.trim().toUIntOrNull() ?: this.safeAnchorDistance,
    startOffset = if (startOffset.isBlank()) null else startOffset.trim().toUIntOrNull() ?: this.startOffset,
)

/** Who plays each team: a person, or the game if its number is in [automatic]. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TeamChips(count: UInt, automatic: Set<UInt>, onToggle: (UInt) -> Unit) {
    val colors = remember(count) { playerColors(count) }
    Text("Teams: tap one to change who plays it", style = MaterialTheme.typography.titleSmall)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        colors.forEachIndexed { i, color ->
            val player = i.toUInt() + 1u
            val byItself = player in automatic
            FilterChip(
                selected = byItself,
                onClick = { onToggle(player) },
                label = { Text("Player $player: ${if (byItself) "automatic" else "manual"}") },
                leadingIcon = {
                    Box(Modifier.size(16.dp).background(parseColor(color), CircleShape))
                },
            )
        }
    }
}

/**
 * Calls [onSubmit] with the board, the dice sides and the automatic players,
 * from 1. [onResume] goes on with the saved match; null if there is none.
 */
@Composable
fun StartScreen(onResume: (() -> Unit)?, onSubmit: (BoardConfig, UInt, List<UInt>) -> Unit) {
    // The defaults live in Rust; the form only shows and edits them.
    val defaults = remember { defaultBoardConfig() }
    var playerCount by remember { mutableStateOf(defaults.playerCount.toString()) }
    var pawnCount by remember { mutableStateOf(defaults.pawnCount.toString()) }
    var trackLength by remember { mutableStateOf(defaults.trackLength.toString()) }
    var hallwayLength by remember { mutableStateOf(defaults.hallwayLength.toString()) }
    var diceSides by remember { mutableStateOf(defaultDiceSides().toString()) }
    var goalIsCell by remember { mutableStateOf(defaults.goalIsCell) }
    var safeGapPattern by remember { mutableStateOf(defaults.safeGapPattern.joinToString(",")) }
    var safeAnchorDistance by remember { mutableStateOf(defaults.safeAnchorDistance.toString()) }
    var startOffset by remember { mutableStateOf(defaults.startOffset?.toString() ?: "") }
    var automatic by remember { mutableStateOf(emptySet<UInt>()) }
    // As withForm reads it.
    val players = playerCount.trim().toUIntOrNull() ?: defaults.playerCount

    Surface(modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier
                .padding(16.dp)
                .verticalScroll(rememberScrollState())
        ) {
            Text(
                text = "Parchiste",
                style = MaterialTheme.typography.headlineMedium,
            )
            if (onResume != null) {
                Spacer(Modifier.height(8.dp))
                Button(onClick = onResume, modifier = Modifier.fillMaxWidth()) {
                    Text("Resume Match")
                }
            }
            Spacer(Modifier.height(16.dp))
            TeamChips(players, automatic) { player ->
                automatic = if (player in automatic) automatic - player else automatic + player
            }
            Spacer(Modifier.height(8.dp))

            Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                // Left column: players, track and hallways.
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = playerCount,
                        onValueChange = { playerCount = it },
                        label = { Text("Player count") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = pawnCount,
                        onValueChange = { pawnCount = it },
                        label = { Text("Pawns per team") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = trackLength,
                        onValueChange = { trackLength = it },
                        label = { Text("Track length") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = hallwayLength,
                        onValueChange = { hallwayLength = it },
                        label = { Text("Hallway length") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = diceSides,
                        onValueChange = { diceSides = it },
                        label = { Text("Dice sides") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Goal is cell", modifier = Modifier.weight(1f))
                        Switch(checked = goalIsCell, onCheckedChange = { goalIsCell = it })
                    }
                }

                // Right column: safe squares, start offset and the build button.
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = safeGapPattern,
                        onValueChange = { safeGapPattern = it },
                        label = { Text("Safe gap pattern (comma-separated)") },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = safeAnchorDistance,
                        onValueChange = { safeAnchorDistance = it },
                        label = { Text("Safe anchor distance") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = startOffset,
                        onValueChange = { startOffset = it },
                        label = { Text("Start offset (optional)") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        onClick = {
                            onSubmit(
                                defaults.withForm(
                                    playerCount = playerCount,
                                    pawnCount = pawnCount,
                                    trackLength = trackLength,
                                    hallwayLength = hallwayLength,
                                    goalIsCell = goalIsCell,
                                    safeGapPattern = safeGapPattern,
                                    safeAnchorDistance = safeAnchorDistance,
                                    startOffset = startOffset,
                                ),
                                diceSides.trim().toUIntOrNull()?.takeIf { it > 0u }
                                    ?: defaultDiceSides(),
                                automatic.filter { it <= players },
                            )
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Build Board")
                    }
                }
            }
        }
    }
}
