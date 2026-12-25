package com.parchiste.android

import android.content.Context
import android.util.AtomicFile
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.io.IOException
import uniffi.parchiste.Game

/**
 * The match that the players saved, kept in a file of the app so that it can go
 * on another day. There is only one: saving a match replaces the one before.
 */
object SavedMatch {
    /** What [Game.resume] takes, or null if nothing was saved. */
    private var text by mutableStateOf<String?>(null)

    /** The match that was saved or loaded last: saving it again loses nothing. */
    private var owner: Game? = null

    private var file: AtomicFile? = null

    val exists get() = text != null

    /** Reads the file, the first time. Call it before anything else. */
    fun load(context: Context) {
        if (file != null) return
        val saved = AtomicFile(File(context.applicationContext.filesDir, "match.json"))
        file = saved
        text = try {
            saved.readFully().decodeToString()
        } catch (e: IOException) {
            null // Nothing was saved.
        }
    }

    /** A new [Game] that goes on from where the saved match was saved. */
    fun resume(): Game = Game.resume(checkNotNull(text)).also { owner = it }

    /** true if saving [game] would lose another match. */
    fun wouldReplace(game: Game) = exists && owner !== game

    /** true if leaving [game] now loses nothing: it is saved as it is, or over. */
    fun isUpToDate(game: Game): Boolean {
        val now = game.save()
        return now == null || now == text
    }

    /** Saves a match as it is now, and returns what to tell the players. */
    fun save(game: Game): String {
        val now = game.save() ?: return "The match is over: there is nothing to save"
        val file = file ?: return FAILED
        try {
            write(file, now)
        } catch (e: IOException) {
            Log.w("SavedMatch", "The match could not be saved", e)
            return FAILED
        }
        text = now
        owner = game
        return "Game saved"
    }

    private fun write(file: AtomicFile, saved: String) {
        val stream = file.startWrite()
        try {
            stream.write(saved.encodeToByteArray())
            file.finishWrite(stream)
        } catch (e: IOException) {
            file.failWrite(stream)
            throw e
        }
    }

    private const val FAILED = "The game could not be saved"
}
