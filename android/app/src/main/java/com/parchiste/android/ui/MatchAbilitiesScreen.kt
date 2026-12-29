package com.parchiste.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.parchiste.AbilityInfo
import uniffi.parchiste.PawnView

private val GAP = 3.dp
private val PADDING = 3.dp

/** Text sizes to try, in sp, the largest first. Effects cannot be read below 7. */
private val EFFECT_SIZES = 16 downTo 7
private val NAME_SIZES = 16 downTo 5

/**
 * How the pawns are laid out: in [columns], with text of [size] sp, and rows as
 * tall as their text needs, in proportion to [rowHeights].
 */
private class Fit(
    val columns: Int,
    val size: Int,
    val texts: List<AnnotatedString>,
    val rowHeights: List<Float>,
)

/**
 * The abilities of every pawn of the match at once, over the whole screen and
 * without scrolling: the text is as large as fits. When there are too many pawns
 * to read what each ability does, only the names are left. Tapping a pawn shows
 * its abilities in full. [infos] are the abilities by number.
 */
@Composable
fun MatchAbilitiesScreen(
    pawns: List<PawnView>,
    infos: Map<UInt, AbilityInfo>,
    onClose: () -> Unit,
) {
    BackHandler(onBack = onClose)
    var opened by remember { mutableStateOf<PawnView?>(null) }
    Surface(Modifier.fillMaxSize()) {
        Column(Modifier.safeDrawingPadding().padding(horizontal = 8.dp)) {
            Row(
                Modifier.height(36.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text("Abilities", style = MaterialTheme.typography.titleMedium)
                Text(
                    "Tap a pawn to enlarge it",
                    Modifier.weight(1f),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                TextButton(
                    onClick = onClose,
                    contentPadding = PaddingValues(horizontal = 12.dp),
                ) { Text("Close") }
            }
            PawnGrid(pawns, infos, Modifier.weight(1f).fillMaxWidth()) { opened = it }
        }
    }
    opened?.let { pawn -> PawnDialog(pawn, infos) { opened = null } }
}

@Composable
private fun PawnGrid(
    pawns: List<PawnView>,
    infos: Map<UInt, AbilityInfo>,
    modifier: Modifier,
    onPawn: (PawnView) -> Unit,
) {
    val measurer = rememberTextMeasurer(cacheSize = 0)
    val density = LocalDensity.current
    val base = MaterialTheme.typography.bodySmall
    // Measuring is slow, and most of what changes in a pawn is not shown here.
    val kits = pawns.map { it.abilities }
    val perTeam = pawns.maxOfOrNull { it.number.toInt() } ?: return
    BoxWithConstraints(modifier.padding(bottom = 4.dp)) {
        val fit = remember(kits, infos, maxWidth, maxHeight, density, base) {
            fit(kits, infos, perTeam, maxWidth, maxHeight, measurer, density, base)
        }
        val style = base.sized(fit.size)
        Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(GAP)) {
            pawns.indices.chunked(fit.columns).forEachIndexed { r, row ->
                Row(
                    Modifier.weight(fit.rowHeights[r]).fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(GAP),
                ) {
                    row.forEach { i ->
                        PawnCell(
                            pawns[i],
                            fit.texts[i],
                            style,
                            Modifier.weight(1f).fillMaxHeight().clickable { onPawn(pawns[i]) },
                        )
                    }
                    // The last row may be short: its pawns stay in their columns.
                    repeat(fit.columns - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun PawnCell(pawn: PawnView, text: AnnotatedString, style: TextStyle, modifier: Modifier) {
    val color = parseColor(pawn.color)
    Row(
        Modifier
            .clip(MaterialTheme.shapes.extraSmall)
            .then(modifier)
            .border(1.dp, color, MaterialTheme.shapes.extraSmall)
            .padding(PADDING),
        horizontalArrangement = Arrangement.spacedBy(PADDING),
    ) {
        PawnBadge(pawn, style, with(LocalDensity.current) { badgeSize(style) })
        Text(text, style = style, overflow = TextOverflow.Ellipsis)
    }
}

/** A pawn as on the board: its number on its team's colour. */
@Composable
private fun PawnBadge(pawn: PawnView, style: TextStyle, size: Dp) {
    Box(
        Modifier.size(size).background(parseColor(pawn.color), CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            pawn.number.toString(),
            color = parseColor(pawn.numberColor),
            fontWeight = FontWeight.Bold,
            style = style,
        )
    }
}

@Composable
private fun PawnDialog(pawn: PawnView, infos: Map<UInt, AbilityInfo>, onClose: () -> Unit) {
    val style = MaterialTheme.typography.titleMedium
    AlertDialog(
        onDismissRequest = onClose,
        confirmButton = { TextButton(onClick = onClose) { Text("Close") } },
        title = { PawnBadge(pawn, style, with(LocalDensity.current) { badgeSize(style) }) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                val kit = pawn.abilities.mapNotNull { infos[it] }
                kit.forEach { AbilityRow(it) }
                if (kit.isEmpty()) Text("No ability")
            }
        },
    )
}

private fun TextStyle.sized(size: Int) =
    copy(fontSize = size.sp, lineHeight = (size * 1.15f).sp, letterSpacing = 0.sp)

private fun Density.badgeSize(style: TextStyle): Dp = style.lineHeight.toDp() * 1.2f

/**
 * The largest text that fits, with what the abilities do if that can be read. If
 * not even the smallest names fit, they are cut.
 */
private fun fit(
    kits: List<List<UInt>>,
    infos: Map<UInt, AbilityInfo>,
    perTeam: Int,
    width: Dp,
    height: Dp,
    measurer: TextMeasurer,
    density: Density,
    base: TextStyle,
): Fit {
    // Teams line up: each takes whole rows, or a row has several whole teams.
    val columns = (1..kits.size).filter { it % perTeam == 0 || perTeam % it == 0 }

    /** What each row needs, in pixels, or null if they do not fit. */
    fun rowHeights(texts: List<AnnotatedString>, columns: Int, size: Int): List<Float>? =
        with(density) {
            val rows = texts.chunked(columns)
            val style = base.sized(size)
            val badge = badgeSize(style)
            val room = (width - GAP * (columns - 1)) / columns - PADDING * 3 - badge
            // A pixel less in each cell, for how the layout rounds.
            val cellWidth = room.toPx().toInt() - 1
            if (cellWidth <= 0) return null
            var left = (height - GAP * (rows.size - 1)).toPx()
            rows.map { row ->
                val tallest = row.maxOf {
                    val laidOut =
                        measurer.measure(it, style, constraints = Constraints(maxWidth = cellWidth))
                    if (it.breaksWords(laidOut::getLineEnd, laidOut.lineCount)) return null
                    laidOut.size.height
                }
                val need = maxOf(tallest.toFloat(), badge.toPx()) + (PADDING * 2).toPx() + 1
                left -= need
                if (left < 0) return null
                need
            }
        }

    fun describeAll(effects: Boolean) =
        kits.map { kit -> describe(kit.mapNotNull { infos[it] }, effects) }

    val names = describeAll(effects = false)
    for ((sizes, texts) in listOf(EFFECT_SIZES to describeAll(effects = true), NAME_SIZES to names)) {
        for (size in sizes) {
            for (count in columns) {
                val heights = rowHeights(texts, count, size) ?: continue
                return Fit(count, size, texts, heights)
            }
        }
    }
    val rows = (kits.size + perTeam - 1) / perTeam
    return Fit(perTeam, NAME_SIZES.last, names, List(rows) { 1f })
}

/** true if a line ends in the middle of a word, because the column is too narrow. */
private fun AnnotatedString.breaksWords(lineEnd: (Int) -> Int, lines: Int) =
    (0 until lines - 1).any {
        val end = lineEnd(it)
        end in 1 until length && text[end - 1].isLetter() && text[end].isLetter()
    }

private fun describe(kit: List<AbilityInfo>, effects: Boolean) = buildAnnotatedString {
    if (kit.isEmpty()) append("No ability")
    kit.forEachIndexed { i, ability ->
        if (i > 0) append("\n")
        withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(ability.name) }
        if (effects) {
            append(": ${ability.effect}")
            if (ability.nerf.isNotEmpty()) append(" ${ability.nerf}")
        }
    }
}
