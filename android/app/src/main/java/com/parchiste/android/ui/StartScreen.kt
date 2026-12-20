package com.parchiste.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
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

private val NamedPlayers = listOf(
    "red" to "Red",
    "blue" to "Blue",
    "green" to "Green",
    "yellow" to "Yellow",
    "purple" to "Purple",
    "orange" to "Orange",
)

private fun generatePlayers(count: Int): String {
    val sb = StringBuilder("[")
    for (i in 0 until count) {
        if (i > 0) sb.append(",")
        val (id, name) = if (i < NamedPlayers.size) {
            NamedPlayers[i]
        } else {
            val n = i + 1
            "player$n" to "Player $n"
        }
        sb.append("""{"id":"$id","name":"$name"}""")
    }
    sb.append("]")
    return sb.toString()
}

private fun buildConfigJson(
    playerCount: Int,
    trackLength: Int,
    hallwayLength: Int,
    goalIsCell: Boolean,
    safeGapPattern: List<Int>,
    safeAnchorDistance: Int,
    startOffset: Int?,
): String {
    val players = generatePlayers(playerCount)
    val gaps = safeGapPattern.joinToString(",")
    val startOffsetJson = startOffset?.toString() ?: "null"
    return """
        {
          "board": {
            "playerCount": $playerCount,
            "trackLength": $trackLength,
            "hallwayLength": $hallwayLength,
            "goalIsCell": $goalIsCell,
            "safeGapPattern": [$gaps],
            "safeAnchorDistance": $safeAnchorDistance,
            "startOffset": $startOffsetJson,
            "players": $players
          },
          "constraints": {
            "minPlayers": 2,
            "maxPlayers": 15,
            "allowedSafeGaps": [5, 7],
            "requiredSafeDistances": [10, 20],
            "startMustBeSafe": false
          }
        }
    """.trimIndent()
}

@Composable
fun StartScreen(onSubmit: (String) -> Unit) {
    var playerCount by remember { mutableStateOf("6") }
    var trackLength by remember { mutableStateOf("17") }
    var hallwayLength by remember { mutableStateOf("9") }
    var goalIsCell by remember { mutableStateOf(true) }
    var safeGapPattern by remember { mutableStateOf("5,5,7") }
    var safeAnchorDistance by remember { mutableStateOf("10") }
    var startOffset by remember { mutableStateOf("") }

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
            Spacer(Modifier.height(16.dp))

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
                            val pc = playerCount.toIntOrNull() ?: 6
                            val tl = trackLength.toIntOrNull() ?: 17
                            val hl = hallwayLength.toIntOrNull() ?: 9
                            val sad = safeAnchorDistance.toIntOrNull() ?: 10
                            val so = startOffset.toIntOrNull()
                            val gaps = safeGapPattern
                                .split(",")
                                .mapNotNull { it.trim().toIntOrNull() }
                                .ifEmpty { listOf(5, 5, 7) }
                            val json = buildConfigJson(
                                playerCount = pc,
                                trackLength = tl,
                                hallwayLength = hl,
                                goalIsCell = goalIsCell,
                                safeGapPattern = gaps,
                                safeAnchorDistance = sad,
                                startOffset = so,
                            )
                            onSubmit(json)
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
