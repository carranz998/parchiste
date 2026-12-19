package com.parchiste.android.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.parchiste.android.BoardViewModel

@Composable
fun BoardScreen(configJson: String) {
    val viewModel = remember { BoardViewModel(configJson) }
    val board = viewModel.board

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
            Spacer(Modifier.height(4.dp))
            Text(
                text = "${board.playerCount} players · ${board.trackLength * board.playerCount} track squares · grid ${board.playerCount}×${board.trackLength + board.stepsToGoal}",
                style = MaterialTheme.typography.bodyMedium,
            )
            Spacer(Modifier.height(12.dp))
            BoardLegend(players = board.players)
            Spacer(Modifier.height(12.dp))
            BoardCanvas(board = board)
        }
    }
}
