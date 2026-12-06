package com.anyconsole.shell.game

import android.content.Context
import android.content.SharedPreferences
import org.json.JSONArray

/** Uma opção que o core oferece ([com.anyconsole.core.ICore.getOptions]). */
data class CoreOption(val key: String, val desc: String, val value: String, val values: List<String>) {
    /** O valor depois deste, voltando ao primeiro no fim. */
    fun next(): String = values.getOrNull((values.indexOf(value) + 1) % values.size.coerceAtLeast(1)) ?: value

    companion object {
        /** O JSON do getOptions; lixo ou formato desconhecido vira lista vazia. */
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
 * Valores que o usuário escolheu pras opções de um core, guardados por core
 * (ou por jogo e core, com [game]) e reaplicados (setOption) antes de cada
 * jogo: primeiro os do core, depois os do jogo por cima.
 */
class CoreOptionStore(private val prefs: SharedPreferences, core: String, game: String? = null) {

    constructor(context: Context, core: String, game: String? = null) : this(prefsOf(context, game != null), core, game)

    private val prefix = if (game == null) "$core\n" else "$game\n$core\n"

    fun saved(): Map<String, String> = prefs.all
        .filterKeys { it.startsWith(prefix) }
        .mapNotNull { (k, v) -> (v as? String)?.let { k.removePrefix(prefix) to it } }
        .toMap()

    fun put(key: String, value: String) = prefs.edit().putString(prefix + key, value).apply()

    /** Volta tudo pro padrão do core. */
    fun clear() {
        val edit = prefs.edit()
        prefs.all.keys.filter { it.startsWith(prefix) }.forEach(edit::remove)
        edit.apply()
    }

    companion object {
        private fun prefsOf(context: Context, perGame: Boolean): SharedPreferences =
            context.getSharedPreferences(if (perGame) "core_options_game" else "core_options", Context.MODE_PRIVATE)

        /** Quantas opções de core o jogo guarda (de qualquer core). */
        fun countForGame(context: Context, game: String): Int =
            prefsOf(context, true).all.keys.count { it.startsWith("$game\n") }

        /** Jogos com opção de core própria. */
        fun gamesWithOptions(context: Context): Set<String> =
            prefsOf(context, true).all.keys.map { it.substringBefore('\n') }.toSet()

        /** Apaga as opções de core próprias do jogo, de todos os cores. */
        fun clearGame(context: Context, game: String) {
            val prefs = prefsOf(context, true)
            val edit = prefs.edit()
            prefs.all.keys.filter { it.startsWith("$game\n") }.forEach(edit::remove)
            edit.apply()
        }
    }
}
