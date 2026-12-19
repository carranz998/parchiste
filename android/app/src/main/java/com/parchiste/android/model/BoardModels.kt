package com.parchiste.android.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class Board(
    val playerCount: Int,
    val trackLength: Int,
    val hallwayLength: Int,
    val goalIsCell: Boolean,
    val stepsToGoal: Int,
    val safeOffsets: List<Int>,
    val startOffset: Int,
    val players: List<Player>,
    val track: List<TrackSquare>,
    val hallways: List<List<HallwayCell>>,
)

@Serializable
data class Player(
    val index: Int,
    val id: String,
    val name: String,
    val start: Int,
    val entry: Int,
)

@Serializable
data class TrackSquare(
    val index: Int,
    val row: Int,
    val column: Int,
    val safe: Boolean,
    val startOf: Int? = null,
    val entryOf: Int? = null,
)

@Serializable
data class HallwayCell(
    val owner: Int,
    val step: Int,
    val isGoal: Boolean,
    val column: Int,
)
