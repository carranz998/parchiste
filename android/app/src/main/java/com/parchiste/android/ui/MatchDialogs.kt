package com.parchiste.android.ui

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import com.parchiste.android.Question

/** Asks a [question] about the match, and calls [onAnswer] with true for yes. */
@Composable
fun QuestionDialog(question: Question, onAnswer: (Boolean) -> Unit) = when (question) {
    Question.LEAVE -> ConfirmDialog(
        title = "Leave the game?",
        text = "What happened since the last save will be lost.",
        confirm = "Leave",
        onAnswer = onAnswer,
    )
    Question.REPLACE_SAVED -> ConfirmDialog(
        title = "Replace the saved game?",
        text = "Another game is saved, and only one can be kept.",
        confirm = "Replace",
        onAnswer = onAnswer,
    )
}

@Composable
private fun ConfirmDialog(
    title: String,
    text: String,
    confirm: String,
    onAnswer: (Boolean) -> Unit,
) {
    AlertDialog(
        onDismissRequest = { onAnswer(false) },
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = { TextButton(onClick = { onAnswer(true) }) { Text(confirm) } },
        dismissButton = { TextButton(onClick = { onAnswer(false) }) { Text("Cancel") } },
    )
}
