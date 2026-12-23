package com.parchiste.android.ui

import android.graphics.Paint
import android.graphics.Typeface
import android.os.SystemClock
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.parchiste.android.BoardImage
import kotlin.math.PI
import kotlin.math.sin
import uniffi.parchiste.PathPoint
import uniffi.parchiste.PawnView
import uniffi.parchiste.TargetView

/** How large one square can get when zoomed all the way in. */
private val MaxCellSize = 120.dp

/** Zoom factor of a double tap on a board shown whole. */
private const val DoubleTapZoom = 4f

/** How far apart the two taps of a double tap can be. */
private val DoubleTapReach = 48.dp

/** How far from its centre a pawn can be tapped, however small it is drawn. */
private val MinPawnReach = 24.dp

/** Size of the halo of a pawn that can move, relative to the pawn. */
private const val HaloScale = 1.35f

/** Size of the dark ring of the selected pawn, relative to the pawn. */
private const val SelectedScale = 1.6f

/** How much bigger a pawn looks in the middle of a hop. */
private const val HopGrowth = 0.35f

private val HaloColor = Color(0xFFFFC107)
private val PawnOutline = Color(0xFF212121)

/** For the numbers on the pawns. Linear, so they do not shake while moving. */
private val NumberPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.LINEAR_TEXT_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply {
    textAlign = Paint.Align.CENTER
    typeface = Typeface.DEFAULT_BOLD
}

/**
 * Shows the board's vector picture filling the available space, with the
 * [pawns] on top, the [moving] one hopping along its path, and the [target]
 * square where the selected one would land; tapping one that can be selected
 * calls [onPawn] with its id, at once. Pinch to
 * zoom, drag with one or more fingers to scroll, double-tap to zoom in on a
 * spot or back out to the whole board.
 *
 * The board never changes, so it has a graphics layer of its own: its drawing
 * commands are recorded once and cached there, and zooming, scrolling or moving
 * a pawn only replays them. They are vectors, not a bitmap, so the board stays
 * sharp at any zoom. The pawns are outside that layer and drawn anew each time.
 */
@Composable
fun ZoomableBoard(
    image: BoardImage,
    pawns: List<PawnView>,
    target: TargetView?,
    moving: MovingPawn?,
    onPawn: (UInt) -> Unit,
    modifier: Modifier = Modifier,
) {
    // The gesture handlers outlive a recomposition; these keep them up to date.
    val currentPawns by rememberUpdatedState(pawns)
    val currentOnPawn by rememberUpdatedState(onPawn)
    val minReachPx = with(LocalDensity.current) { MinPawnReach.toPx() }
    val maxCellPx = with(LocalDensity.current) { MaxCellSize.toPx() }
    var viewport by remember { mutableStateOf(IntSize.Zero) }
    // Screen position = offset + board position × scale. 0 = not fitted yet.
    var scale by remember { mutableFloatStateOf(0f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    val boardWidth = image.picture.width.toFloat()
    val boardHeight = image.picture.height.toFloat()

    fun fitScale(): Float =
        minOf(viewport.width / boardWidth, viewport.height / boardHeight)

    fun maxScale(): Float = maxOf(fitScale() * DoubleTapZoom, maxCellPx / image.cellSize)

    /** Keeps the board on screen: centred along a side it fits, else edge to edge. */
    fun clamp(o: Offset, s: Float): Offset {
        fun axis(value: Float, view: Int, content: Float): Float {
            val size = content * s
            return if (size <= view) (view - size) / 2f else value.coerceIn(view - size, 0f)
        }
        return Offset(axis(o.x, viewport.width, boardWidth), axis(o.y, viewport.height, boardHeight))
    }

    /** Sets the scale, keeping the board point under [focus] where it is. */
    fun zoomTo(newScale: Float, focus: Offset, pan: Offset = Offset.Zero) {
        val s = newScale.coerceIn(fitScale(), maxScale())
        val o = focus - (focus - offset) * (s / scale) + pan
        offset = clamp(o, s)
        scale = s
    }

    fun fit() {
        scale = fitScale()
        offset = clamp(Offset.Zero, scale)
    }

    /** The selectable pawn nearest to a point of the screen, if any is close. */
    fun pawnAt(tap: Offset): PawnView? = currentPawns
        .filter { it.selectable }
        .map { it to (offset + Offset(it.x, it.y) * scale - tap).getDistance() }
        .filter { (pawn, distance) ->
            distance <= maxOf(pawn.radius * HaloScale * scale, minReachPx)
        }
        .minByOrNull { (_, distance) -> distance }
        ?.first

    Box(
        modifier
            .fillMaxSize()
            .clipToBounds()
            .onSizeChanged {
                viewport = it
                if (it.width > 0 && it.height > 0) {
                    if (scale == 0f) fit() else zoomTo(scale, Offset.Zero)
                }
            }
            .pointerInput(Unit) {
                detectTransformGestures { centroid, pan, zoom, _ ->
                    if (scale > 0f) zoomTo(scale * zoom, centroid, pan)
                }
            }
            .pointerInput(Unit) {
                // Double taps are told apart here: given an onDoubleTap,
                // detectTapGestures holds back every tap until it knows there is
                // no second one, and a pawn has to respond at once.
                var lastTap: Offset? = null
                var lastTime = 0L
                detectTapGestures { tap ->
                    val now = SystemClock.uptimeMillis()
                    val isDouble = now - lastTime <= viewConfiguration.doubleTapTimeoutMillis &&
                        lastTap?.let { (it - tap).getDistance() <= DoubleTapReach.toPx() } == true
                    lastTap = null
                    val pawn = pawnAt(tap)
                    if (pawn != null) {
                        currentOnPawn(pawn.id)
                    } else if (!isDouble) {
                        lastTap = tap
                        lastTime = now
                    } else if (scale > 0f) {
                        if (scale > fitScale() * 1.01f) fit() else zoomTo(scale * DoubleTapZoom, tap)
                    }
                }
            },
    ) {
        // Static: the draw block reads no state, so it runs once. Moving the
        // view only changes the layer's properties.
        Box(
            Modifier
                .fillMaxSize()
                .graphicsLayer {
                    transformOrigin = TransformOrigin(0f, 0f)
                    scaleX = scale
                    scaleY = scale
                    translationX = offset.x
                    translationY = offset.y
                }
                .drawBehind {
                    drawIntoCanvas { it.nativeCanvas.drawPicture(image.picture) }
                },
        )
        // Dynamic: drawn again whenever a pawn or the view moves.
        Canvas(Modifier.fillMaxSize()) {
            withTransform({
                translate(offset.x, offset.y)
                scale(scale, scale, pivot = Offset.Zero)
            }) {
                if (target != null) drawTarget(target)
                val (onTheirWay, still) = pawns.partition { it.id == moving?.move?.id }
                still.forEach { drawPawn(it, Offset(it.x, it.y), it.radius) }
                // Last, so it passes over the others.
                if (moving != null) {
                    val (center, size) = pawnOnPath(moving.move.path, moving.progress.value)
                    onTheirWay.forEach { drawPawn(it, center, it.radius * size) }
                }
            }
        }
    }
}

/** A colour from the library, #rrggbb, for Compose. */
internal fun parseColor(color: String): Color = Color(android.graphics.Color.parseColor(color))

/**
 * Where a moving pawn is, at [t] from 0 to 1 of its move, and its size relative
 * to a still pawn.
 */
private fun pawnOnPath(path: List<PathPoint>, t: Float): Pair<Offset, Float> {
    val hops = path.size - 1
    val hop = (t * hops).toInt().coerceAtMost(hops - 1)
    val f = t * hops - hop
    val (a, b) = path[hop] to path[hop + 1]
    val center = Offset(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f)
    return center to 1f + HopGrowth * sin(PI.toFloat() * f)
}

private fun DrawScope.drawTarget(target: TargetView) {
    val line = target.size * 0.12f
    val corner = Offset(target.x + line / 2, target.y + line / 2)
    val size = Size(target.size - line, target.size - line)
    drawRect(parseColor(target.color).copy(alpha = 0.45f), corner, size)
    drawRect(PawnOutline, corner, size, style = Stroke(line))
}

private fun DrawScope.drawPawn(pawn: PawnView, center: Offset, radius: Float) {
    if (pawn.selected) drawCircle(PawnOutline, radius * SelectedScale, center)
    if (pawn.movable || pawn.selected) drawCircle(HaloColor, radius * HaloScale, center)
    drawCircle(parseColor(pawn.color), radius, center)
    drawCircle(PawnOutline, radius, center, style = Stroke(radius * 0.2f))

    // Its number, centred.
    val text = pawn.number.toString()
    NumberPaint.color = android.graphics.Color.parseColor(pawn.numberColor)
    NumberPaint.textSize = radius * if (text.length == 1) 1.3f else 1f
    val baseline = center.y - (NumberPaint.ascent() + NumberPaint.descent()) / 2
    drawIntoCanvas { it.nativeCanvas.drawText(text, center.x, baseline, NumberPaint) }
}
