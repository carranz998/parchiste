package com.parchiste.android

import uniffi.parchiste.AbilityInfo
import uniffi.parchiste.Game
import uniffi.parchiste.allAbilities

/** The match being played, for the activities to share. */
object CurrentMatch {
    /** null with none, as after the system closes the app in the background. */
    var game: Game? = null
}

/** Every ability, by its number. They never change. */
val abilities: Map<UInt, AbilityInfo> by lazy { allAbilities().associateBy { it.number } }
