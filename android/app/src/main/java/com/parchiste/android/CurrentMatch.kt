package com.parchiste.android

import uniffi.parchiste.AbilityInfo
import uniffi.parchiste.Game

/** The match being played, for the activities to share. */
object CurrentMatch {
    /** null with none, as after the system closes the app in the background. */
    var game: Game? = null
        set(value) {
            field = value
            abilities = value?.abilities().orEmpty().associateBy { it.number }
        }

    /** Every ability, by its number, with what it costs in [game]. */
    var abilities: Map<UInt, AbilityInfo> = emptyMap()
        private set
}

/** Those of the match being played. */
val abilities: Map<UInt, AbilityInfo> get() = CurrentMatch.abilities
