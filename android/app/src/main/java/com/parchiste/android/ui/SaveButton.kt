package com.parchiste.android.ui

import android.widget.Toast
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.parchiste.android.SavedMatch
import uniffi.parchiste.Game

/** Saves the match as it is now, after asking if another one would be lost. */
@Composable
fun SaveButton(game: Game) {
    val context = LocalContext.current
    var asking by remember { mutableStateOf(false) }
    fun save() = Toast.makeText(context, SavedMatch.save(game), Toast.LENGTH_SHORT).show()

    OutlinedButton(onClick = { if (SavedMatch.wouldReplace(game)) asking = true else save() }) {
        Text("Save match")
    }
    if (asking) {
        ConfirmDialog(
            title = "Replace the saved game?",
            text = "Another game is saved, and only one can be kept.",
            confirm = "Replace",
            onConfirm = {
                asking = false
                save()
            },
            onCancel = { asking = false },
        )
    }
}

/** Asks before leaving a match that is not saved as it is now. */
@Composable
fun LeaveDialog(onLeave: () -> Unit, onCancel: () -> Unit) = ConfirmDialog(
    title = "Leave the game?",
    text = "What happened since the last save will be lost.",
    confirm = "Leave",
    onConfirm = onLeave,
    onCancel = onCancel,
)

@Composable
private fun ConfirmDialog(
    title: String,
    text: String,
    confirm: String,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = { TextButton(onClick = onConfirm) { Text(confirm) } },
        dismissButton = { TextButton(onClick = onCancel) { Text("Cancel") } },
    )
}
