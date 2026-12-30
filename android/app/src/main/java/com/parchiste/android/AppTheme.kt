package com.parchiste.android

import android.content.Context
import android.content.res.Configuration
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/**
 * The theme of the app, white or black. The choice is kept for the next time.
 * Until there is one, the theme is that of the phone when the app starts.
 */
class AppTheme(context: Context) {
    private val settings =
        context.applicationContext.getSharedPreferences("settings", Context.MODE_PRIVATE)

    /** true for the black theme. */
    var dark by mutableStateOf(settings.getBoolean(DARK, context.isNight()))
        private set

    fun choose(dark: Boolean) {
        this.dark = dark
        settings.edit().putBoolean(DARK, dark).apply()
    }

    private companion object {
        const val DARK = "dark"

        fun Context.isNight(): Boolean {
            val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
            return night == Configuration.UI_MODE_NIGHT_YES
        }
    }
}
