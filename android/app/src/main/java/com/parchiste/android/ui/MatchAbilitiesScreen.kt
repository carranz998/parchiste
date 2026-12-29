package com.parchiste.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import uniffi.parchiste.AbilityInfo
import uniffi.parchiste.PawnView

/**
 * What every pawn of the match can do, over the whole screen: one pawn below
 * another, each as wide as the screen. It scrolls if they do not all fit.
 * [infos] are the abilities by number.
 */
@Composable
fun MatchAbilitiesScreen(
    pawns: List<PawnView>,
    infos: Map<UInt, AbilityInfo>,
    onClose: () -> Unit,
) {
    BackHandler(onBack = onClose)
    Surface(Modifier.fillMaxSize()) {
        Column(Modifier.safeDrawingPadding().padding(horizontal = 8.dp)) {
            // Stays in place while the abilities scroll.
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Pawn abilities", Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
                TextButton(onClick = onClose) { Text("Close") }
            }
            LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
                items(pawns, key = { it.id.toInt() }) { pawn ->
                    PawnAbilities(pawn, pawn.abilities.mapNotNull { infos[it] })
                    HorizontalDivider()
                }
            }
        }
    }
}

/** A pawn as on the board, its number on its team's colour, and what it can do. */
@Composable
private fun PawnAbilities(pawn: PawnView, kit: List<AbilityInfo>) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Box(
            Modifier.size(28.dp).background(parseColor(pawn.color), CircleShape),
            contentAlignment = Alignment.Center,
        ) { Text(pawn.number.toString(), color = parseColor(pawn.numberColor)) }
        Column(Modifier.weight(1f)) {
            kit.forEach { AbilityRow(it) }
            if (kit.isEmpty()) Text("No ability", Modifier.padding(8.dp))
        }
    }
}
