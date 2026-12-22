package com.parchiste.android.ui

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
import uniffi.parchiste.PawnView

/** How large one square can get when zoomed all the way in. */
private val MaxCellSize = 120.dp

/** Zoom factor of a double tap on a board shown whole. */
private const val DoubleTapZoom = 4f

/** How far from its centre a pawn can be tapped, however small it is drawn. */
private val MinPawnReach = 24.dp

/** Size of the halo of a pawn that can move, relative to the pawn. */
private const val HaloScale = 1.35f

private val HaloColor = Color(0xFFFFC107)
private val PawnOutline = Color(0xFF212121)

/**
 * Shows the board's vector picture filling the available space, with the
 * [pawns] on top; tapping one that can move calls [onPawn] with its id. Pinch to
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

    /** The movable pawn nearest to a point of the screen, if any is close. */
    fun pawnAt(tap: Offset): PawnView? = currentPawns
        .filter { it.movable }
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
                detectTapGestures(
                    onTap = { tap -> pawnAt(tap)?.let { currentOnPawn(it.id) } },
                    onDoubleTap = { tap ->
                        if (scale > 0f) {
                            if (scale > fitScale() * 1.01f) fit() else zoomTo(scale * DoubleTapZoom, tap)
                        }
                    },
                )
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
                pawns.forEach { drawPawn(it) }
            }
        }
    }
}

/** A colour from the library, #rrggbb, for Compose. */
internal fun parseColor(color: String): Color = Color(android.graphics.Color.parseColor(color))

private fun DrawScope.drawPawn(pawn: PawnView) {
    val center = Offset(pawn.x, pawn.y)
    if (pawn.movable) drawCircle(HaloColor, pawn.radius * HaloScale, center)
    drawCircle(parseColor(pawn.color), pawn.radius, center)
    drawCircle(PawnOutline, pawn.radius, center, style = Stroke(pawn.radius * 0.2f))
}
