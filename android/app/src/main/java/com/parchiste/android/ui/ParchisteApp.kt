package com.parchiste.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import com.parchiste.android.AppTheme
import com.parchiste.android.MatchState
import com.parchiste.android.MatchViewModel

/** The match while there is one, or else the screens to open one. */
@Composable
fun ParchisteApp(match: MatchViewModel, theme: AppTheme) {
    val state by match.state.collectAsState()
    // true while a new match is set up.
    var starting by rememberSaveable { mutableStateOf(false) }

    if (state != MatchState.Closed) {
        BoardScreen(state, match)
    } else if (starting) {
        BackHandler { starting = false }
        StartScreen { config, diceSides, automatic ->
            starting = false
            match.start(config, diceSides, automatic, theme.dark)
        }
    } else {
        HomeScreen(
            canLoad = match.canResume,
            onLoad = { match.resume(theme.dark) },
            onNew = { starting = true },
            dark = theme.dark,
            onTheme = theme::choose,
        )
    }
}
