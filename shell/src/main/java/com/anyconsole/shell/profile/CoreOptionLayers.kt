package com.anyconsole.shell.profile

/** Who set a core option that the shell sends. */
enum class OptionSource { PROFILE, CORE, GAME }

/**
 * The core options in force for one game, weakest first: the core's own default and the
 * plugin's default (the core starts with them, so the shell sends nothing for them), then
 * [profile], what the user chose for the core ([core]) and for the game ([game]). The user's
 * choice always wins. The profile is never saved with the user's choices: it would look like
 * one and stop following the rules.
 */
data class CoreOptionLayers(
    val profile: Map<String, String> = emptyMap(),
    val core: Map<String, String> = emptyMap(),
    val game: Map<String, String> = emptyMap(),
) {
    /** What goes to the core before loadGame, each key once with the strongest value. */
    fun merged(): Map<String, String> = profile + core + game

    /** The strongest level that sets [key]; null: the core's or the plugin's default. */
    fun source(key: String): OptionSource? = when (key) {
        in game -> OptionSource.GAME
        in core -> OptionSource.CORE
        in profile -> OptionSource.PROFILE
        else -> null
    }

    /** The menu marks [key] as automatic: the profile set it and the core shows that value. */
    fun isAutomatic(key: String, current: String): Boolean =
        source(key) == OptionSource.PROFILE && profile[key] == current

    /**
     * Whether forgetting the user's value for [key] where the menu is saving ([perGame]: this
     * game only) brings back the profile's. In the game's scope a value chosen for the whole
     * core would win instead, so that is not "automatic".
     */
    fun canGoAutomatic(key: String, perGame: Boolean): Boolean =
        key in profile && if (perGame) key in game && key !in core else key in core && key !in game
}
