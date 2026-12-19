package com.parchiste.android.ui.theme

import androidx.compose.ui.graphics.Color

/** Named player colors (matched by player id). */
val PlayerColorMap = mapOf(
    "red" to Color(0xFFE53935),
    "blue" to Color(0xFF1E88E5),
    "green" to Color(0xFF43A047),
    "yellow" to Color(0xFFFDD835),
    "purple" to Color(0xFF8E24AA),
    "orange" to Color(0xFFFB8C00),
)

/** Fallback palette for ids not in [PlayerColorMap]. */
val PlayerPalette = listOf(
    Color(0xFFE53935),
    Color(0xFF1E88E5),
    Color(0xFF43A047),
    Color(0xFFFDD835),
    Color(0xFF8E24AA),
    Color(0xFFFB8C00),
    Color(0xFF00ACC1),
    Color(0xFFD81B60),
    Color(0xFF7CB342),
    Color(0xFF3949AB),
    Color(0xFFFF7043),
    Color(0xFF26A69A),
    Color(0xFFC0CA33),
    Color(0xFF5C6BC0),
    Color(0xFFEC407A),
)

fun playerColor(id: String, index: Int): Color =
    PlayerColorMap[id.lowercase()] ?: PlayerPalette[index % PlayerPalette.size]
