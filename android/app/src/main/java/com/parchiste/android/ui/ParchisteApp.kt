package com.parchiste.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import uniffi.parchiste.BoardConfig

sealed interface Screen {
    data object Start : Screen
    data class BoardView(val config: BoardConfig) : Screen
}

@Composable
fun ParchisteApp() {
    var screen by remember { mutableStateOf<Screen>(Screen.Start) }

    when (val current = screen) {
        is Screen.Start -> {
            StartScreen(onSubmit = { config -> screen = Screen.BoardView(config) })
        }
        is Screen.BoardView -> {
            BackHandler { screen = Screen.Start }
            BoardScreen(config = current.config, onBack = { screen = Screen.Start })
        }
    }
}
