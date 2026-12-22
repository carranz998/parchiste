package com.parchiste.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.parchiste.android.BoardState
import com.parchiste.android.loadBoard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.parchiste.BoardConfig

@Composable
fun BoardScreen(config: BoardConfig, diceSides: UInt, onBack: () -> Unit) {
    val state by produceState<BoardState>(BoardState.Loading, config, diceSides) {
        value = withContext(Dispatchers.Default) { loadBoard(config, diceSides) }
    }

    Surface(modifier = Modifier.fillMaxSize()) {
        when (val s = state) {
            is BoardState.Loading -> Box(contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            is BoardState.Ready -> {
                var view by remember(s) { mutableStateOf(s.game.view()) }
                Column {
                    ZoomableBoard(
                        image = s.image,
                        pawns = view.pawns,
                        onPawn = { view = s.game.movePawn(it) },
                        modifier = Modifier.weight(1f),
                    )
                    DiceBar(sides = diceSides, view = view, onRoll = { view = s.game.roll() })
                }
            }
            is BoardState.Failed -> Column(
                modifier = Modifier
                    .padding(16.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Text(
                    text = s.message,
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodyLarge,
                )
                Button(onClick = onBack) { Text("Back") }
            }
        }
    }
}
