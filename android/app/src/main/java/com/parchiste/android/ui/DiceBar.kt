package com.parchiste.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import uniffi.parchiste.GameView

/** Whose turn it is, a button that rolls the dice, the last roll and what to do next. */
@Composable
fun DiceBar(sides: UInt, view: GameView, onRoll: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(8.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(24.dp).background(parseColor(view.turnColor), CircleShape))
        Button(onClick = onRoll, enabled = view.canRoll) { Text("Roll 1–$sides") }
        Text(
            text = view.roll?.toString() ?: "–",
            style = MaterialTheme.typography.headlineMedium,
        )
        Text(text = view.message, modifier = Modifier.weight(1f, fill = false))
    }
}
