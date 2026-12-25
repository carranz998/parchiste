package com.parchiste.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.parchiste.android.ui.AbilityScreen
import com.parchiste.android.ui.LeaveDialog
import com.parchiste.android.ui.theme.ParchisteTheme

/**
 * Where the teams pick their pawns' abilities, one at a time and in turn, when
 * a match starts. An ability that a team picked cannot be picked again. It also
 * opens later in the match, when an ability lets a player pick another.
 *
 * It works on [CurrentMatch], and ends with RESULT_OK once there is nothing left
 * to pick. Leaving before that ends with RESULT_CANCELED.
 */
class AbilityActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val game = CurrentMatch.game
        if (game == null) {
            finish()
            return
        }
        setContent {
            ParchisteTheme {
                AbilityScreen(
                    game = game,
                    onDone = {
                        setResult(RESULT_OK)
                        finish()
                    },
                )
                var leaving by remember { mutableStateOf(false) }
                BackHandler {
                    when {
                        // In the middle of a match it has to be picked: going
                        // back would only leave the match.
                        game.view().draft?.inMatch == true -> {}
                        SavedMatch.isUpToDate(game) -> finish()
                        else -> leaving = true
                    }
                }
                if (leaving) LeaveDialog(onLeave = ::finish, onCancel = { leaving = false })
            }
        }
    }
}
