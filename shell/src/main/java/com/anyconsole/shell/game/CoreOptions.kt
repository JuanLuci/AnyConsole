package com.anyconsole.shell.game

import android.content.Context
import android.content.SharedPreferences
import org.json.JSONArray

/** An option the core offers ([com.anyconsole.core.ICore.getOptions]). */
data class CoreOption(val key: String, val desc: String, val value: String, val values: List<String>) {
    /** The value after this one, wrapping to the first at the end. */
    fun next(): String = values.getOrNull((values.indexOf(value) + 1) % values.size.coerceAtLeast(1)) ?: value

    companion object {
        /** The getOptions JSON; garbage or an unknown format becomes an empty list. */
        fun parse(json: String?): List<CoreOption> = runCatching {
            val array = JSONArray(json ?: return emptyList())
            (0 until array.length()).mapNotNull { i ->
                val o = array.optJSONObject(i) ?: return@mapNotNull null
                val key = o.optString("key").takeIf { it.isNotEmpty() } ?: return@mapNotNull null
                val values = o.optJSONArray("values")?.let { v -> (0 until v.length()).map { v.optString(it) } }.orEmpty()
                if (values.isEmpty()) return@mapNotNull null
                CoreOption(key, o.optString("desc").ifEmpty { key }, o.optString("value", values.first()), values)
            }
        }.getOrDefault(emptyList())
    }
}

/**
 * Values the user picked for a core's options, stored per core
 * (or per game and core, with [game]) and reapplied (setOption) before each
 * game: first the core's, then the game's on top.
 */
class CoreOptionStore(private val prefs: SharedPreferences, core: String, game: String? = null) {

    constructor(context: Context, core: String, game: String? = null) : this(prefsOf(context, game != null), core, game)

    private val prefix = if (game == null) "$core\n" else "$game\n$core\n"

    fun saved(): Map<String, String> = prefs.all
        .filterKeys { it.startsWith(prefix) }
        .mapNotNull { (k, v) -> (v as? String)?.let { k.removePrefix(prefix) to it } }
        .toMap()

    fun put(key: String, value: String) = prefs.edit().putString(prefix + key, value).apply()

    /** Forgets one choice, so the level below it (the device profile, the core) decides again. */
    fun remove(key: String) = prefs.edit().remove(prefix + key).apply()

    /** Resets everything to the core's defaults. */
    fun clear() {
        val edit = prefs.edit()
        prefs.all.keys.filter { it.startsWith(prefix) }.forEach(edit::remove)
        edit.apply()
    }

    companion object {
        private fun prefsOf(context: Context, perGame: Boolean): SharedPreferences =
            context.getSharedPreferences(if (perGame) "core_options_game" else "core_options", Context.MODE_PRIVATE)

        /** How many core options the game stores (from any core). */
        fun countForGame(context: Context, game: String): Int =
            prefsOf(context, true).all.keys.count { it.startsWith("$game\n") }

        /** Games with their own core options. */
        fun gamesWithOptions(context: Context): Set<String> =
            prefsOf(context, true).all.keys.map { it.substringBefore('\n') }.toSet()

        /** Deletes the game's own core options, for all cores. */
        fun clearGame(context: Context, game: String) {
            val prefs = prefsOf(context, true)
            val edit = prefs.edit()
            prefs.all.keys.filter { it.startsWith("$game\n") }.forEach(edit::remove)
            edit.apply()
        }
    }
}
