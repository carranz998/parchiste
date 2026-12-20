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
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.parchiste.android.BoardState
import com.parchiste.android.loadBoard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.parchiste.BoardConfig

@Composable
fun BoardScreen(config: BoardConfig, onBack: () -> Unit) {
    val state by produceState<BoardState>(BoardState.Loading, config) {
        value = withContext(Dispatchers.Default) { loadBoard(config) }
    }

    Surface(modifier = Modifier.fillMaxSize()) {
        when (val s = state) {
            is BoardState.Loading -> Box(contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            is BoardState.Ready -> ZoomableBoard(image = s.image)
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
