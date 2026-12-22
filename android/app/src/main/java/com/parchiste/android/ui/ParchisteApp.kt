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
    data class BoardView(val config: BoardConfig, val diceSides: UInt) : Screen
}

@Composable
fun ParchisteApp() {
    var screen by remember { mutableStateOf<Screen>(Screen.Start) }

    when (val current = screen) {
        is Screen.Start -> {
            StartScreen(onSubmit = { config, diceSides -> screen = Screen.BoardView(config, diceSides) })
        }
        is Screen.BoardView -> {
            BackHandler { screen = Screen.Start }
            BoardScreen(
                config = current.config,
                diceSides = current.diceSides,
                onBack = { screen = Screen.Start },
            )
        }
    }
}
