package com.parchiste.android

import androidx.lifecycle.ViewModel
import uniffi.parchiste.Board
import uniffi.parchiste.buildBoard

class BoardViewModel(configJson: String) : ViewModel() {

    val board: Board = buildBoard(configJson)
}
