package com.parchiste.android

import android.graphics.Picture
import com.caverock.androidsvg.SVG
import kotlin.math.ceil
import uniffi.parchiste.BoardConfig
import uniffi.parchiste.renderBoardSvg

/**
 * A board ready to draw: its SVG recorded once as a vector [Picture], whose
 * width and height are the board's size. The board never changes afterwards.
 */
class BoardImage(val picture: Picture, val cellSize: Float)

sealed interface BoardState {
    data object Loading : BoardState
    class Ready(val image: BoardImage) : BoardState
    class Failed(val message: String) : BoardState
}

/**
 * Builds the board in Rust, which returns it as SVG, and records that SVG
 * into a [Picture]. Slow for big boards: call it off the main thread.
 * Parameters that break the design rules come back as [BoardState.Failed],
 * never as a crash.
 */
fun loadBoard(config: BoardConfig): BoardState = try {
    val board = renderBoardSvg(config)
    val picture = SVG.getFromString(board.svg)
        .renderToPicture(ceil(board.width).toInt(), ceil(board.height).toInt())
    BoardState.Ready(BoardImage(picture, board.cellSize))
} catch (e: Exception) {
    BoardState.Failed(e.message ?: e.toString())
} catch (e: OutOfMemoryError) {
    BoardState.Failed("The board is too large for this device's memory.")
}
