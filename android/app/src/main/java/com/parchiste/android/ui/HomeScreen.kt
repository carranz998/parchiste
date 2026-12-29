package com.parchiste.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.parchiste.android.AppTheme

/** The first screen. [canLoad] is false while no game is saved. */
@Composable
fun HomeScreen(canLoad: Boolean, onLoad: () -> Unit, onNew: () -> Unit) {
    Surface(Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier.safeDrawingPadding(),
            verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text("Parchiste", style = MaterialTheme.typography.headlineLarge)
            Button(onClick = onLoad, enabled = canLoad, modifier = Modifier.width(280.dp)) {
                Text("Load saved game")
            }
            Button(onClick = onNew, modifier = Modifier.width(280.dp)) {
                Text("Start new game")
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Theme")
                ThemeChip("White", dark = false)
                ThemeChip("Black", dark = true)
            }
        }
    }
}

@Composable
private fun ThemeChip(name: String, dark: Boolean) {
    FilterChip(
        selected = AppTheme.dark == dark,
        onClick = { AppTheme.choose(dark) },
        label = { Text(name) },
    )
}
