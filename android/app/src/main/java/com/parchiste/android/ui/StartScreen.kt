package com.parchiste.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
    startOffset = if (startOffset.isBlank()) null else startOffset.trim().toUIntOrNull() ?: this.startOffset,
)

/** Who plays each team: a person, or the game if its number is in [automatic]. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TeamChips(count: UInt, automatic: Set<UInt>, onToggle: (UInt) -> Unit) {
    val colors = remember(count) { playerColors(count) }
    Text("Teams: tap one to change who plays it", style = MaterialTheme.typography.labelLarge)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        colors.forEachIndexed { i, color ->
            val player = i.toUInt() + 1u
            val byItself = player in automatic
            FilterChip(
                selected = byItself,
                onClick = { onToggle(player) },
                label = { Text("$player ${if (byItself) "automatic" else "manual"}") },
                leadingIcon = {
                    Box(Modifier.size(16.dp).background(parseColor(color), CircleShape))
                },
            )
        }
    }
}

/**
 * A one-line form cell: the label, then room for [digits] characters. Longer
 * values scroll inside it. Tapping the label edits the value too.
 */
@Composable
private fun CompactField(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    digits: Int,
    placeholder: String = "",
    keyboardType: KeyboardType = KeyboardType.Number,
) {
    val colors = MaterialTheme.colorScheme
    val textStyle = MaterialTheme.typography.bodyLarge
    var focused by remember { mutableStateOf(false) }
    // In sp, so that it grows with the font size of the phone.
    val valueWidth = with(LocalDensity.current) { (digits * 10).sp.toDp() }
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        singleLine = true,
        textStyle = textStyle.copy(color = colors.onSurface),
        cursorBrush = SolidColor(colors.primary),
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
        modifier = Modifier.onFocusChanged { focused = it.isFocused },
        decorationBox = { input ->
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier
                    .border(
                        width = if (focused) 2.dp else 1.dp,
                        color = if (focused) colors.primary else colors.outline,
                        shape = MaterialTheme.shapes.small,
                    )
                    .heightIn(min = 40.dp)
                    .padding(horizontal = 10.dp),
            ) {
                Text(label, color = colors.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                Box(Modifier.width(valueWidth)) {
                    if (value.isEmpty()) {
                        Text(
                            placeholder,
                            color = colors.onSurfaceVariant,
                            style = textStyle,
                            softWrap = false,
                            overflow = TextOverflow.Visible,
                        )
                    }
                    input()
                }
            }
        },
    )
}

/** Calls [onSubmit] with the board, the dice sides and the automatic players, from 1. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun StartScreen(onSubmit: (BoardConfig, UInt, List<UInt>) -> Unit) {
    // The defaults live in Rust; the form only shows and edits them.
    val defaults = remember { defaultBoardConfig() }
    var playerCount by remember { mutableStateOf(defaults.playerCount.toString()) }
    var pawnCount by remember { mutableStateOf(defaults.pawnCount.toString()) }
    var trackLength by remember { mutableStateOf(defaults.trackLength.toString()) }
    var hallwayLength by remember { mutableStateOf(defaults.hallwayLength.toString()) }
    var diceSides by remember { mutableStateOf(defaultDiceSides().toString()) }
    var goalIsCell by remember { mutableStateOf(defaults.goalIsCell) }
    var safeGapPattern by remember { mutableStateOf(defaults.safeGapPattern.joinToString(",")) }
    var startOffset by remember { mutableStateOf(defaults.startOffset?.toString() ?: "") }
    var automatic by remember { mutableStateOf(emptySet<UInt>()) }
    // As withForm reads it.
    val players = playerCount.trim().toUIntOrNull() ?: defaults.playerCount

    Surface(modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier
                .systemBarsPadding()
                .displayCutoutPadding()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // Stays in place while the form scrolls.
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "New game",
                    style = MaterialTheme.typography.titleLarge,
                    modifier = Modifier.weight(1f),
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
                                startOffset = startOffset,
                            ),
                            diceSides.trim().toUIntOrNull()?.takeIf { it > 0u }
                                ?: defaultDiceSides(),
                            automatic.filter { it <= players },
                        )
                    },
                ) {
                    Text("Build Board")
                }
            }

            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                // Above the teams, so that the keyboard does not cover it.
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    CompactField("Players", playerCount, { playerCount = it }, digits = 2)
                    CompactField("Pawns per team", pawnCount, { pawnCount = it }, digits = 1)
                    CompactField("Dice sides", diceSides, { diceSides = it }, digits = 3)
                    CompactField("Track length", trackLength, { trackLength = it }, digits = 5)
                    CompactField("Hallway length", hallwayLength, { hallwayLength = it }, digits = 4)
                    // Empty means that new pawns start at the entry.
                    CompactField(
                        "Start offset",
                        startOffset,
                        { startOffset = it },
                        digits = 5,
                        placeholder = "entry",
                    )
                    CompactField(
                        "Safe gaps",
                        safeGapPattern,
                        { safeGapPattern = it },
                        digits = 7,
                        placeholder = defaults.safeGapPattern.joinToString(","),
                        keyboardType = KeyboardType.Text,
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier
                            .toggleable(goalIsCell, role = Role.Checkbox) { goalIsCell = it }
                            .heightIn(min = 40.dp)
                            .padding(start = 4.dp),
                    ) {
                        Checkbox(checked = goalIsCell, onCheckedChange = null)
                        Text("Goal is cell", style = MaterialTheme.typography.bodyMedium)
                    }
                }
                TeamChips(players, automatic) { player ->
                    automatic = if (player in automatic) automatic - player else automatic + player
                }
            }
        }
    }
}
