package com.parchiste.android

import android.graphics.Picture
import java.io.IOException
import uniffi.parchiste.AbilityInfo
import uniffi.parchiste.BoardConfig
import uniffi.parchiste.DraftView
import uniffi.parchiste.GameInterface
import uniffi.parchiste.GameView
import uniffi.parchiste.MatchInfo
import uniffi.parchiste.PathPoint
import uniffi.parchiste.PawnMove

val CONFIG = BoardConfig(2u, 4u, 17u, 9u, true, listOf(7u, 5u, 5u), null)

fun viewOf(
    message: String = "",
    goesOn: Boolean = false,
    moves: List<PawnMove> = emptyList(),
    draft: DraftView? = null,
) = GameView(
    pawns = emptyList(),
    moves = moves,
    actions = emptyList(),
    target = null,
    tokens = emptyList(),
    squares = emptyList(),
    draft = draft,
    turnColor = "#000001",
    roll = 1u,
    movingColor = "#000002",
    movingRoll = 2u,
    goesOn = goesOn,
    delayMs = 1000u,
    message = message,
)

fun move() = PawnMove(0u, 100u, listOf(PathPoint(0f, 0f), PathPoint(1f, 0f)), 180u)

fun draftOf(inMatch: Boolean) =
    DraftView(1u, "#000001", "pick", emptyList(), emptyList(), false, false, inMatch)

/** Notes what is asked of it in [calls], and answers with [next]. */
class FakeGame(var next: GameView = viewOf()) : GameInterface {
    val calls = mutableListOf<String>()

    /** What it is saved as, or null once it is over. */
    var text: String? = "start"

    private fun played(call: String): GameView {
        calls += call
        text = "after $call"
        return next
    }

    override fun abilities() = emptyList<AbilityInfo>()
    override fun act(id: String) = played("act $id")
    override fun clickPawn(id: UInt) = played("click $id")
    override fun config() = CONFIG
    override fun goOn() = played("go on")
    override fun info() = MatchInfo(15u, emptyList(), emptyList())
    override fun pickAbility(pawn: UInt, ability: String) = played("pick $pawn $ability")
    override fun save() = text
    override fun skipPick() = played("skip")
    override fun undoPick() = played("undo")
    override fun view() = next
}

class FakeEngine(private val game: GameInterface) : Engine {
    var error: String? = null

    override fun start(config: BoardConfig, diceSides: UInt, automatic: List<UInt>): GameInterface {
        error?.let { throw IllegalArgumentException(it) }
        return game
    }

    override fun resume(saved: String) = game
    override fun draw(config: BoardConfig, dark: Boolean) = BoardImage(Picture(), 20f)
}

class FakeFile(var text: String? = null) : TextFile {
    var isFull = false

    override fun read() = text
    override fun write(text: String) {
        if (isFull) throw IOException("no space")
        this.text = text
    }
}
