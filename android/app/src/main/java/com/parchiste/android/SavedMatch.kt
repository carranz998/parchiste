package com.parchiste.android

import android.util.AtomicFile
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.io.IOException
import uniffi.parchiste.GameInterface

/** Where a text is kept when the app is closed. */
interface TextFile {
    /** null if nothing was written. */
    fun read(): String?

    /** Replaces the text. If it throws an [IOException], the old one is still there. */
    fun write(text: String)
}

/** A [TextFile] that is never left half written. */
class SafeTextFile(file: File) : TextFile {
    private val file = AtomicFile(file)

    override fun read(): String? = try {
        file.readFully().decodeToString()
    } catch (e: IOException) {
        null // Nothing was saved.
    }

    override fun write(text: String) {
        val stream = file.startWrite()
        try {
            stream.write(text.encodeToByteArray())
            file.finishWrite(stream)
        } catch (e: IOException) {
            file.failWrite(stream)
            Log.w("SafeTextFile", "The file could not be written", e)
            throw e
        }
    }
}

/**
 * The match that the players saved, kept in a [file] so that it can go on another
 * day. There is only one: saving a match replaces the one before.
 */
class SavedMatch(private val file: TextFile) {
    /** What [Engine.resume] takes, or null if nothing was saved. */
    private var text by mutableStateOf(file.read())

    /** The match that was saved or loaded last: saving it again loses nothing. */
    private var owner: GameInterface? = null

    val exists get() = text != null

    /** The match that [open] goes on with, from where the saved one was saved. */
    fun resume(open: (String) -> GameInterface): GameInterface =
        open(checkNotNull(text)).also { owner = it }

    /** true if saving [game] would lose another match. */
    fun wouldReplace(game: GameInterface) = exists && owner !== game

    /** true if leaving [game] now loses nothing: it is saved as it is, or over. */
    fun isUpToDate(game: GameInterface): Boolean {
        val now = game.save()
        return now == null || now == text
    }

    /** Saves a match as it is now, and returns what to tell the players. */
    fun save(game: GameInterface): String {
        val now = game.save() ?: return "The match is over: there is nothing to save"
        try {
            file.write(now)
        } catch (e: IOException) {
            return "The game could not be saved"
        }
        text = now
        owner = game
        return "Game saved"
    }
}
