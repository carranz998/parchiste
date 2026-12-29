package com.parchiste.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.parchiste.android.ui.ParchisteApp
import com.parchiste.android.ui.theme.ParchisteTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        AppTheme.load(this)
        SavedMatch.load(this)
        setContent {
            ParchisteTheme {
                ParchisteApp()
            }
        }
    }
}
