package com.parchiste.android.ui.theme

import android.app.Activity
import android.graphics.drawable.ColorDrawable
import android.view.Window
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.core.view.WindowCompat
import com.parchiste.android.AppTheme

private val White = lightColorScheme(background = Color.White, surface = Color.White)
private val Black = darkColorScheme(background = Color.Black, surface = Color.Black)

/** Draws [content] in the theme that [AppTheme] says, and the system bars to match. */
@Composable
fun ParchisteTheme(content: @Composable () -> Unit) {
    val dark = AppTheme.dark
    val colors = if (dark) Black else White
    val window = (LocalContext.current as? Activity)?.window
    SideEffect { window?.match(colors.background, dark) }
    MaterialTheme(
        colorScheme = colors,
        content = content,
    )
}

/** Since Android 15 the bars are transparent, and only their icons change. */
@Suppress("DEPRECATION")
private fun Window.match(background: Color, dark: Boolean) {
    setBackgroundDrawable(ColorDrawable(background.toArgb()))
    statusBarColor = background.toArgb()
    navigationBarColor = background.toArgb()
    WindowCompat.getInsetsController(this, decorView).apply {
        isAppearanceLightStatusBars = !dark
        isAppearanceLightNavigationBars = !dark
    }
}
