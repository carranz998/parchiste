package com.parchiste.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.parchiste.android.SavedMatch
import uniffi.parchiste.Game

sealed interface Screen {
    data object Start : Screen

    /** The match that [open] starts or resumes. */
    class BoardView(val open: () -> Game) : Screen
}

@Composable
fun ParchisteApp() {
    var screen by remember { mutableStateOf<Screen>(Screen.Start) }

    when (val current = screen) {
        is Screen.Start -> {
            val saved = SavedMatch.text
            // A new match that waits for the player to give up the saved one.
            var waiting by remember { mutableStateOf<Screen?>(null) }
            StartScreen(
                onResume = saved?.let { { screen = Screen.BoardView { Game.resume(it) } } },
                onSubmit = { config, diceSides, automatic ->
                    val new = Screen.BoardView { Game.withAbilities(config, diceSides, automatic) }
                    if (saved == null) screen = new else waiting = new
                },
            )
            waiting?.let { new ->
                ReplaceDialog(onReplace = { screen = new }, onCancel = { waiting = null })
            }
        }
        is Screen.BoardView -> {
            BackHandler { screen = Screen.Start }
            BoardScreen(open = current.open, onBack = { screen = Screen.Start })
        }
    }
}

@Composable
private fun ReplaceDialog(onReplace: () -> Unit, onCancel: () -> Unit) {
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text("Start a new match?") },
        text = { Text("The saved match will be lost.") },
        confirmButton = { TextButton(onClick = onReplace) { Text("Start") } },
        dismissButton = { TextButton(onClick = onCancel) { Text("Cancel") } },
    )
}
