package com.parchiste.android

import android.content.Context
import android.util.AtomicFile
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.io.IOException
import java.util.concurrent.Executors
import uniffi.parchiste.Game

/**
 * The last match that was not finished, kept in a file of the app so that it can
 * go on another day. There is only one: saving a match replaces the one before.
 */
object SavedMatch {
    /** What [Game.resume] takes, or null if there is no match to resume. */
    var text by mutableStateOf<String?>(null)
        private set

    private var file: AtomicFile? = null

    // One thread, so that the file always ends up with the last save.
    private val disk = Executors.newSingleThreadExecutor()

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

    /** Saves a match as it is now, or forgets it if it is over. */
    fun save(game: Game) {
        val saved = game.save()
        if (saved == text) return
        text = saved
        val file = file ?: return
        disk.execute { if (saved == null) file.delete() else write(file, saved) }
    }

    private fun write(file: AtomicFile, saved: String) {
        try {
            val stream = file.startWrite()
            try {
                stream.write(saved.encodeToByteArray())
                file.finishWrite(stream)
            } catch (e: IOException) {
                file.failWrite(stream)
                throw e
            }
        } catch (e: IOException) {
            // A full disk must not stop the match.
            Log.w("SavedMatch", "The match could not be saved", e)
        }
    }
}
