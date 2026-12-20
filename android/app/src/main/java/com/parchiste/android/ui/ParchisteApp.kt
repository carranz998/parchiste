package com.parchiste.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

sealed interface Screen {
    data object Start : Screen
    data class BoardView(val configJson: String) : Screen
}

@Composable
fun ParchisteApp() {
    var screen by remember { mutableStateOf<Screen>(Screen.Start) }

    when (val current = screen) {
        is Screen.Start -> {
            StartScreen(onSubmit = { configJson ->
                screen = Screen.BoardView(configJson)
            })
        }
        is Screen.BoardView -> {
            BackHandler { screen = Screen.Start }
            BoardScreen(configJson = current.configJson, onBack = { screen = Screen.Start })
        }
    }
}
