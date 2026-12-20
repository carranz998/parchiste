package com.parchiste.android.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.parchiste.android.BoardViewModel

@Composable
fun BoardScreen(configJson: String) {
    val viewModel = remember { BoardViewModel(configJson) }
    val board = viewModel.board

    Surface(modifier = Modifier.fillMaxSize()) {
        Box(contentAlignment = Alignment.Center) {
            BoardCanvas(board = board)
        }
    }
}
