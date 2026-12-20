package com.parchiste.android

import android.graphics.Picture
import com.caverock.androidsvg.SVG
import uniffi.parchiste.renderBoardSvg

/** A board ready to draw: its SVG recorded once as a vector [Picture]. */
class BoardImage(
    val picture: Picture,
    val width: Float,
    val height: Float,
    val cellSize: Float,
)

sealed interface BoardState {
    data object Loading : BoardState
    class Ready(val image: BoardImage) : BoardState
    class Failed(val message: String) : BoardState
}

/**
 * Builds the board in Rust, which returns it as SVG, and records that SVG
 * into a [Picture]. Slow for big boards: call it off the main thread.
 * Rejected configs come back as [BoardState.Failed], never as a crash.
 */
fun loadBoard(configJson: String): BoardState = try {
    val board = renderBoardSvg(configJson)
    val svg = SVG.getFromString(board.svg)
    val picture = svg.renderToPicture(
        kotlin.math.ceil(board.width).toInt(),
        kotlin.math.ceil(board.height).toInt(),
    )
    BoardState.Ready(BoardImage(picture, board.width, board.height, board.cellSize))
} catch (e: Exception) {
    BoardState.Failed(e.message ?: e.toString())
} catch (e: OutOfMemoryError) {
    BoardState.Failed("The board is too large for this device's memory.")
}
