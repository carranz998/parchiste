package com.parchiste.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.parchiste.android.ui.BoardScreen
import com.parchiste.android.ui.theme.ParchisteTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val configJson = assets.open("board_parameters.json")
            .bufferedReader()
            .use { it.readText() }
        setContent {
            ParchisteTheme {
                BoardScreen(configJson = configJson)
            }
        }
    }
}
