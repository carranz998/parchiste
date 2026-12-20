package com.parchiste.android.ui

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.parchiste.android.BoardImage

/** How large one square can get when zoomed all the way in. */
private val MaxCellSize = 120.dp

/** Zoom factor of a double tap on a board shown whole. */
private const val DoubleTapZoom = 4f

/**
 * Shows the board's vector picture filling the available space. Pinch to
 * zoom, drag with one or more fingers to scroll, double-tap to zoom in on a
 * spot or back out to the whole board. The picture stays sharp at any zoom:
 * it is vector drawing replayed each frame, not a bitmap.
 */
@Composable
fun ZoomableBoard(image: BoardImage, modifier: Modifier = Modifier) {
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
                detectTapGestures(onDoubleTap = { tap ->
                    if (scale > 0f) {
                        if (scale > fitScale() * 1.01f) fit() else zoomTo(scale * DoubleTapZoom, tap)
                    }
                })
            }
            .drawBehind {
                if (scale <= 0f) return@drawBehind
                drawIntoCanvas { canvas ->
                    val native = canvas.nativeCanvas
                    val saved = native.save()
                    native.translate(offset.x, offset.y)
                    native.scale(scale, scale)
                    native.drawPicture(image.picture)
                    native.restoreToCount(saved)
                }
            },
    )
}
