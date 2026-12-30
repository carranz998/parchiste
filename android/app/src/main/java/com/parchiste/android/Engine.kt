package com.parchiste.android

import android.graphics.Picture
import com.caverock.androidsvg.SVG
import kotlin.math.ceil
import uniffi.parchiste.BoardConfig
import uniffi.parchiste.Game
import uniffi.parchiste.GameInterface
import uniffi.parchiste.renderBoardSvg

/**
 * A board ready to draw: its SVG recorded once as a vector [Picture], whose
 * width and height are the board's size. The board never changes afterwards.
 */
class BoardImage(val picture: Picture, val cellSize: Float)

/**
 * What a match needs from the Rust library, so that the tests can do without it.
 * All of it is slow for big boards, and throws an exception with a message for
 * the players if it cannot be done.
 */
interface Engine {
    /** A new match, where the [automatic] players, from 1, play by themselves. */
    fun start(config: BoardConfig, diceSides: UInt, automatic: List<UInt>): GameInterface

    /** Goes on with a match from the text it was saved as. */
    fun resume(saved: String): GameInterface

    /** Draws a board. With [dark], its colours are for a black background. */
    fun draw(config: BoardConfig, dark: Boolean): BoardImage
}

object RustEngine : Engine {
    override fun start(config: BoardConfig, diceSides: UInt, automatic: List<UInt>) =
        Game.withAbilities(config, diceSides, automatic)

    override fun resume(saved: String) = Game.resume(saved)

    override fun draw(config: BoardConfig, dark: Boolean): BoardImage {
        val board = renderBoardSvg(config, dark)
        val picture = SVG.getFromString(board.svg)
            .renderToPicture(ceil(board.width).toInt(), ceil(board.height).toInt())
        return BoardImage(picture, board.cellSize)
    }
}
