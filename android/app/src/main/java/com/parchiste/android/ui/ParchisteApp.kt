package com.parchiste.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.parchiste.android.SavedMatch
import uniffi.parchiste.Game

sealed interface Screen {
    data object Home : Screen

    /** Where a new match is set up. */
    data object Start : Screen

    /** The match that [open] starts or resumes. */
    class BoardView(val open: () -> Game) : Screen
}

@Composable
fun ParchisteApp() {
    var screen by remember { mutableStateOf<Screen>(Screen.Home) }

    when (val current = screen) {
        is Screen.Home -> HomeScreen(
            canLoad = SavedMatch.exists,
            onLoad = { screen = Screen.BoardView { SavedMatch.resume() } },
            onNew = { screen = Screen.Start },
        )
        is Screen.Start -> {
            BackHandler { screen = Screen.Home }
            StartScreen { config, diceSides, automatic ->
                screen = Screen.BoardView { Game.withAbilities(config, diceSides, automatic) }
            }
        }
        is Screen.BoardView -> BoardScreen(open = current.open, onBack = { screen = Screen.Home })
    }
}
