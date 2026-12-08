package com.anyconsole.shell.game

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

/** A game cheat: name, code in the core's format and whether it's enabled. */
data class Cheat(val name: String, val code: String, val enabled: Boolean = true)

/**
 * Cheats per game. The code goes as the core understands it (Game Genie, Action
 * Replay, GameShark, address+value...); the app doesn't interpret it, it only stores
 * it and sends the enabled ones through [com.anyconsole.core.ICore.setCheats].
 */
object Cheats {

    fun encode(list: List<Cheat>): String = JSONArray(
        list.map { JSONObject().put("name", it.name).put("code", it.code).put("enabled", it.enabled) },
    ).toString()

    fun decode(json: String?): List<Cheat> {
        val array = json?.let { runCatching { JSONArray(it) }.getOrNull() } ?: return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            val o = array.optJSONObject(i) ?: return@mapNotNull null
            val code = o.optString("code").takeIf { it.isNotBlank() } ?: return@mapNotNull null
            Cheat(o.optString("name"), code, o.optBoolean("enabled", true))
        }
    }

    /** The enabled codes, one per cheat (line break becomes "+", as in .cht files). */
    fun codes(list: List<Cheat>): List<String> =
        list.filter { it.enabled && it.code.isNotBlank() }.map { it.code.trim().lines().joinToString("+") { l -> l.trim() } }

    /**
     * libretro .cht file:
     * ```
     * cheats = 2
     * cheat0_desc = "Infinite lives"
     * cheat0_code = "SXIOPO"
     * cheat0_enable = false
     * ```
     * Comes in disabled unless the file says `true`.
     */
    fun parseCht(text: String): List<Cheat> {
        val values = HashMap<String, String>()
        for (raw in text.lineSequence()) {
            val line = raw.trim()
            if (line.startsWith("#")) continue
            val eq = line.indexOf('=')
            if (eq <= 0) continue
            val key = line.substring(0, eq).trim().lowercase()
            values[key] = line.substring(eq + 1).trim().removeSurrounding("\"")
        }
        val indices = values.keys.mapNotNull { CHT_KEY.matchEntire(it)?.groupValues?.get(1)?.toIntOrNull() }.toSortedSet()
        return indices.mapNotNull { i ->
            val code = values["cheat${i}_code"]?.takeIf { it.isNotBlank() } ?: return@mapNotNull null
            val name = values["cheat${i}_desc"]?.takeIf { it.isNotBlank() } ?: code
            Cheat(name, code, values["cheat${i}_enable"].equals("true", ignoreCase = true))
        }
    }

    private val CHT_KEY = Regex("cheat(\\d+)_code")
}

/** The stored cheats of each game. */
class CheatStore(context: Context, private val game: String) {
    private val prefs = context.getSharedPreferences("cheats", Context.MODE_PRIVATE)

    fun load(): List<Cheat> = Cheats.decode(prefs.getString(game, null))

    fun save(list: List<Cheat>) {
        if (list.isEmpty()) prefs.edit().remove(game).apply() else prefs.edit().putString(game, Cheats.encode(list)).apply()
    }
}

/** The game's discs (disc swapping), from [com.anyconsole.core.ICore.getDiscs]. */
data class Discs(val index: Int, val labels: List<String?>) {
    val count: Int get() = labels.size

    companion object {
        /** null if the core doesn't swap discs. */
        fun parse(json: String?): Discs? {
            val o = json?.let { runCatching { JSONObject(it) }.getOrNull() } ?: return null
            val count = o.optInt("count", -1)
            if (count <= 0) return null
            val array = o.optJSONArray("labels")
            val labels = (0 until count).map { i ->
                array?.takeIf { i < it.length() && !it.isNull(i) }?.optString(i)?.takeIf { it.isNotBlank() }
            }
            return Discs(o.optInt("index", 0), labels)
        }
    }
}
