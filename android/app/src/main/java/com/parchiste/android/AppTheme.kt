package com.parchiste.android

import android.content.Context
import android.content.SharedPreferences
import android.content.res.Configuration
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** The theme of the app, white or black. The choice is kept for the next time. */
object AppTheme {
    /** true for the black theme. */
    var dark by mutableStateOf(false)
        private set

    private var settings: SharedPreferences? = null

    /**
     * Reads the choice, the first time. Until there is one, the theme is that of
     * the phone when the app starts. Call it before anything else.
     */
    fun load(context: Context) {
        if (settings != null) return
        val saved = context.applicationContext.getSharedPreferences("settings", Context.MODE_PRIVATE)
        settings = saved
        val night = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
        dark = saved.getBoolean(DARK, night == Configuration.UI_MODE_NIGHT_YES)
    }

    fun choose(dark: Boolean) {
        this.dark = dark
        settings?.edit()?.putBoolean(DARK, dark)?.apply()
    }

    private const val DARK = "dark"
}
