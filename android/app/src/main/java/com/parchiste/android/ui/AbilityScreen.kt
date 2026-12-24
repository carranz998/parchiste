package com.parchiste.android.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.parchiste.android.SavedMatch
import com.parchiste.android.abilities
import uniffi.parchiste.AbilityInfo
import uniffi.parchiste.DraftPawn
import uniffi.parchiste.DraftView
import uniffi.parchiste.Game
import uniffi.parchiste.GameView
import uniffi.parchiste.allTags
import uniffi.parchiste.searchAbilities

/**
 * The team that picks, its pawns, and the abilities that nobody has: pick a
 * pawn, an ability from the list, and confirm. Then it is the next team's turn.
 */
@Composable
fun AbilityScreen(game: Game, onDone: () -> Unit) {
    var draft by remember { mutableStateOf(game.view().draft) }
    // A new pick starts with nothing chosen.
    var pawn by remember(draft) { mutableStateOf(firstFree(draft)) }
    var ability by remember(draft) { mutableStateOf<UInt?>(null) }
    var search by remember(draft) { mutableStateOf("") }
    var tags by remember(draft) { mutableStateOf(emptySet<String>()) }
    var showTags by remember { mutableStateOf(false) }
    val list = remember(draft, search, tags) { LazyListState() }

    val current = draft
    if (current == null) {
        LaunchedEffect(Unit) { onDone() }
        return
    }
    fun next(view: GameView) {
        SavedMatch.save(game)
        draft = view.draft
    }

    val taken = remember(current) { current.taken.toSet() }
    val shown = remember(taken, search, tags) {
        searchAbilities(search, tags.toList()).filterNot { it in taken }.map(abilities::getValue)
    }
    fun toggle(tag: String) {
        tags = if (tag in tags) tags - tag else tags + tag
    }
    if (showTags) {
        TagDialog(tags, shown.size, ::toggle, onClear = { tags = emptySet() }) { showTags = false }
    }

    Surface(Modifier.fillMaxSize()) {
        Row(
            Modifier.safeDrawingPadding().imePadding().padding(8.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Column(
                Modifier.width(260.dp).fillMaxHeight().verticalScroll(rememberScrollState()),
            ) {
                // Close together, so that it all fits on a phone.
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(Modifier.size(24.dp).background(parseColor(current.color), CircleShape))
                    Text(current.text, style = MaterialTheme.typography.titleMedium)
                }
                current.pawns.forEach {
                    PawnSlot(
                        pawn = it,
                        selected = it.index == pawn,
                        enabled = it.ability == null || current.canSkip,
                        onClick = { pawn = it.index },
                    )
                }
                val picked = ability
                Button(
                    onClick = { if (picked != null) next(game.pickAbility(pawn, picked)) },
                    enabled = picked != null,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(picked?.let { "Pick ${abilities.getValue(it).name}" } ?: "Pick an ability")
                }
                OutlinedButton(
                    onClick = { next(game.pickAbility(pawn, shown.random().number)) },
                    enabled = shown.isNotEmpty(),
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Random") }
                if (current.canSkip) {
                    OutlinedButton(
                        onClick = { next(game.skipPick()) },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Keep these") }
                }
            }
            Column(Modifier.weight(1f)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = search,
                        onValueChange = { search = it },
                        label = { Text("Search ${abilities.size - taken.size} abilities") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedButton(onClick = { showTags = true }) { Text("Tags") }
                }
                if (tags.isNotEmpty()) {
                    Row(
                        Modifier.horizontalScroll(rememberScrollState()),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text("${shown.size} found")
                        tags.forEach { TagChip(it, selected = true) { toggle(it) } }
                    }
                }
                LazyColumn(Modifier.fillMaxSize(), state = list) {
                    items(shown, key = { it.number.toInt() }) {
                        AbilityRow(
                            it,
                            Modifier
                                .background(
                                    if (it.number == ability) MaterialTheme.colorScheme.primaryContainer
                                    else MaterialTheme.colorScheme.surface,
                                )
                                .clickable { ability = it.number },
                            showTags = it.number == ability,
                        )
                        HorizontalDivider()
                    }
                }
            }
        }
    }
}

private fun firstFree(draft: DraftView?): UInt =
    draft?.pawns?.firstOrNull { it.ability == null }?.index ?: 0u

/** Every tag, by group: an ability needs one of the chosen tags of each group. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TagDialog(
    chosen: Set<String>,
    found: Int,
    onToggle: (String) -> Unit,
    onClear: () -> Unit,
    onClose: () -> Unit,
) {
    val groups = remember { allTags() }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("Tags") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                groups.forEach { group ->
                    Text(group.name, style = MaterialTheme.typography.titleSmall)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        group.tags.forEach { TagChip(it, it in chosen) { onToggle(it) } }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text("Show $found") } },
        dismissButton = {
            TextButton(onClick = onClear, enabled = chosen.isNotEmpty()) { Text("Clear") }
        },
    )
}

@Composable
private fun TagChip(tag: String, selected: Boolean, onClick: () -> Unit) {
    FilterChip(selected = selected, onClick = onClick, label = { Text(tag) })
}

@Composable
private fun PawnSlot(pawn: DraftPawn, selected: Boolean, enabled: Boolean, onClick: () -> Unit) {
    val name = pawn.ability?.let { abilities[it]?.name } ?: "No ability yet"
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        border = BorderStroke(
            if (selected) 3.dp else 1.dp,
            if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
        ),
        modifier = Modifier.fillMaxWidth(),
    ) { Text("Pawn ${pawn.number}: $name", Modifier.weight(1f)) }
}

/** What an ability is called and does. */
@Composable
fun AbilityRow(ability: AbilityInfo, modifier: Modifier = Modifier, showTags: Boolean = false) {
    Column(modifier.fillMaxWidth().padding(8.dp)) {
        Text(ability.name, style = MaterialTheme.typography.titleSmall)
        Text(ability.effect, style = MaterialTheme.typography.bodyMedium)
        if (ability.nerf.isNotEmpty()) {
            Text(
                ability.nerf,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (showTags) {
            Text(
                ability.tags.joinToString(" · "),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.primary,
            )
        }
    }
}
