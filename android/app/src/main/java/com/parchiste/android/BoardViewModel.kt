package com.parchiste.android

import androidx.lifecycle.ViewModel
import com.parchiste.android.model.Board
import kotlinx.serialization.json.Json
import uniffi.parchiste.buildBoardJson

class BoardViewModel(configJson: String) : ViewModel() {

    private val json = Json { ignoreUnknownKeys = true }

    val board: Board = run {
        val boardJson = buildBoardJson(configJson)
        json.decodeFromString<Board>(boardJson)
    }
}
