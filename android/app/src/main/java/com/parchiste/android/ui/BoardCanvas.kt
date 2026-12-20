package com.parchiste.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.Path
import com.parchiste.android.ui.theme.playerColor
import uniffi.parchiste.Board

private val RegularFill = Color(0xFFEEEEEE)
private val RegularBorder = Color(0xFFBDBDBD)
private val SafeFill = Color(0xFFC8E6C9)
private val SafeBorder = Color(0xFF66BB6A)
private val HallwayAlpha = 0.30f

@Composable
fun BoardCanvas(board: Board, modifier: Modifier = Modifier) {
    val cols = board.trackLength + board.stepsToGoal
    val rows = board.playerCount
    val aspect = cols.toFloat() / rows.toFloat()

    Canvas(
        // No fill modifier: aspectRatio picks the largest size with this
        // ratio that fits both the available width and height.
        modifier = modifier.aspectRatio(aspect)
    ) {
        val cellW = size.width / cols
        val cellH = size.height / rows

        // Build lookup sets for quick classification.
        val safeColumns = board.safeOffsets.toSet()
        val startByRow = board.track
            .filter { it.startOf != null }
            .associate { it.row to it.column }
        val entryByRow = board.track
            .filter { it.entryOf != null }
            .associate { it.row to it.column }

        // Draw track squares.
        for (row in 0 until rows) {
            for (col in 0 until board.trackLength) {
                val x = col * cellW
                val y = row * cellH
                val isSafe = col in safeColumns
                val fill = if (isSafe) SafeFill else RegularFill
                val border = if (isSafe) SafeBorder else RegularBorder

                drawRect(fill, Offset(x, y), Size(cellW, cellH))
                drawRect(border, Offset(x, y), Size(cellW, cellH), style = Stroke(1f))

                val pColor = playerColor(board.players[row].id, row)

                // Start marker: small circle.
                if (startByRow[row] == col) {
                    drawCircle(
                        color = pColor,
                        radius = cellW.coerceAtMost(cellH) * 0.2f,
                        center = Offset(x + cellW / 2, y + cellH / 2),
                    )
                }

                // Entry marker: diamond.
                if (entryByRow[row] == col) {
                    drawDiamond(pColor, x, y, cellW, cellH)
                }
            }
        }

        // Draw hallways.
        for (row in 0 until rows) {
            val pColor = playerColor(board.players[row].id, row)
            for (cell in board.hallways[row]) {
                val x = (board.trackLength + cell.step - 1) * cellW
                val y = row * cellH
                val hallFill = pColor.copy(alpha = HallwayAlpha)

                drawRect(hallFill, Offset(x, y), Size(cellW, cellH))
                drawRect(pColor, Offset(x, y), Size(cellW, cellH), style = Stroke(1f))

                // Goal marker: solid circle.
                if (cell.isGoal) {
                    drawCircle(
                        color = pColor,
                        radius = cellW.coerceAtMost(cellH) * 0.25f,
                        center = Offset(x + cellW / 2, y + cellH / 2),
                    )
                }
            }
        }
    }
}

private fun DrawScope.drawDiamond(color: Color, x: Float, y: Float, w: Float, h: Float) {
    val cx = x + w / 2
    val cy = y + h / 2
    val rx = w * 0.22f
    val ry = h * 0.22f
    val path = Path().apply {
        moveTo(cx, cy - ry)
        lineTo(cx + rx, cy)
        lineTo(cx, cy + ry)
        lineTo(cx - rx, cy)
        close()
    }
    drawPath(path, color)
}
