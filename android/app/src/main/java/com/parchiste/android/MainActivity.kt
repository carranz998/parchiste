package com.parchiste.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.viewModels
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.parchiste.android.ui.ParchisteApp
import com.parchiste.android.ui.theme.ParchisteTheme
import java.io.File

/** The only activity. It puts the parts of the app together. */
class MainActivity : ComponentActivity() {
    private val match: MatchViewModel by viewModels {
        val file = File(applicationContext.filesDir, "match.json")
        viewModelFactory {
            initializer { MatchViewModel(SavedMatch(SafeTextFile(file)), RustEngine) }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val theme = AppTheme(this)
        setContent {
            ParchisteTheme(theme.dark) {
                ParchisteApp(match, theme)
            }
        }
    }
}
