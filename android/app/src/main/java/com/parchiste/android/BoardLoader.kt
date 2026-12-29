package com.parchiste.android

import android.graphics.Picture
import com.caverock.androidsvg.SVG
import kotlin.math.ceil
import uniffi.parchiste.Game
import uniffi.parchiste.renderBoardSvg

/**
 * A board ready to draw: its SVG recorded once as a vector [Picture], whose
 * width and height are the board's size. The board never changes afterwards.
 */
class BoardImage(val picture: Picture, val cellSize: Float)

sealed interface BoardState {
    data object Loading : BoardState
    class Ready(val image: BoardImage, val game: Game) : BoardState
    class Failed(val message: String) : BoardState
}

/**
 * Opens a game, new or saved, builds its board in Rust, which returns it as
 * SVG, and records that SVG into a [Picture]. Slow for big boards: call it off
 * the main thread. Parameters that break the design rules, and saved matches
 * that cannot be read, come back as [BoardState.Failed], never as a crash. With
 * [dark], the colours of the board are for a black background.
 */
fun loadBoard(dark: Boolean, open: () -> Game): BoardState = try {
    val game = open()
    val board = renderBoardSvg(game.config(), dark)
    val picture = SVG.getFromString(board.svg)
        .renderToPicture(ceil(board.width).toInt(), ceil(board.height).toInt())
    BoardState.Ready(BoardImage(picture, board.cellSize), game)
} catch (e: Exception) {
    BoardState.Failed(e.message ?: e.toString())
} catch (e: OutOfMemoryError) {
    BoardState.Failed("The board is too large for this device's memory.")
}
