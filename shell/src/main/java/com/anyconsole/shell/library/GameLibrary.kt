package com.anyconsole.shell.library

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject

/** Um jogo que o usuário adicionou à biblioteca. */
data class Game(
    val uri: Uri,
    val fileName: String,
    val title: String,
    val console: String,
    /** [com.anyconsole.shell.CoreInfo.id] do core escolhido pra abrir este jogo. */
    val coreId: String,
    val addedAt: Long,
    val lastPlayedAt: Long? = null,
) {
    val id: String get() = uri.toString()
    val extension: String get() = fileName.substringAfterLast('.', "").lowercase()
}

/**
 * Jogos adicionados pelo usuário. O shell guarda a permissão persistente de
 * leitura de cada URI, então o jogo continua abrível depois de reiniciar o app.
 *
 * Pequeno o bastante pra caber em SharedPreferences como JSON; quando a
 * biblioteca crescer (varredura de pastas, capas), isto vira um banco.
 */
class GameLibrary private constructor(context: Context) {

    private val app = context.applicationContext
    private val prefs = app.getSharedPreferences("library", Context.MODE_PRIVATE)
    private val _games = MutableStateFlow(load())
    val games: StateFlow<List<Game>> = _games.asStateFlow()

    fun add(uri: Uri, fileName: String, console: String, coreId: String): Game {
        try {
            app.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        } catch (e: SecurityException) {
            // Provedor sem permissão persistente: o jogo abre agora, mas pode
            // deixar de abrir depois de reiniciar o aparelho.
        }
        val game = Game(
            uri = uri,
            fileName = fileName,
            title = cleanTitle(fileName),
            console = console,
            coreId = coreId,
            addedAt = System.currentTimeMillis(),
        )
        update { list -> list.filterNot { it.id == game.id } + game }
        return game
    }

    fun remove(game: Game) {
        update { list -> list.filterNot { it.id == game.id } }
        try {
            app.contentResolver.releasePersistableUriPermission(game.uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        } catch (e: SecurityException) {
            // já não tinha
        }
    }

    fun markPlayed(game: Game) {
        val now = System.currentTimeMillis()
        update { list -> list.map { if (it.id == game.id) it.copy(lastPlayedAt = now) else it } }
    }

    fun displayName(uri: Uri): String {
        app.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0)?.let { return it }
        }
        return uri.lastPathSegment?.substringAfterLast('/') ?: uri.toString()
    }

    private fun update(block: (List<Game>) -> List<Game>) {
        val next = block(_games.value)
        _games.value = next
        save(next)
    }

    private fun load(): List<Game> {
        val raw = prefs.getString(KEY, null) ?: return emptyList()
        return try {
            val arr = JSONArray(raw)
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                Game(
                    uri = Uri.parse(o.getString("uri")),
                    fileName = o.getString("fileName"),
                    title = o.getString("title"),
                    console = o.getString("console"),
                    coreId = o.getString("coreId"),
                    addedAt = o.getLong("addedAt"),
                    lastPlayedAt = if (o.has("lastPlayedAt")) o.getLong("lastPlayedAt") else null,
                )
            }
        } catch (e: org.json.JSONException) {
            emptyList()
        }
    }

    private fun save(list: List<Game>) {
        val arr = JSONArray()
        list.forEach { g ->
            arr.put(
                JSONObject()
                    .put("uri", g.uri.toString())
                    .put("fileName", g.fileName)
                    .put("title", g.title)
                    .put("console", g.console)
                    .put("coreId", g.coreId)
                    .put("addedAt", g.addedAt)
                    .apply { g.lastPlayedAt?.let { put("lastPlayedAt", it) } },
            )
        }
        prefs.edit().putString(KEY, arr.toString()).apply()
    }

    companion object {
        private const val KEY = "games"

        @Volatile
        private var instance: GameLibrary? = null

        fun get(context: Context): GameLibrary =
            instance ?: synchronized(this) { instance ?: GameLibrary(context).also { instance = it } }

        /** "Lunar_Drift (USA) [!].iso" → "Lunar Drift". */
        fun cleanTitle(fileName: String): String {
            val base = fileName.substringBeforeLast('.')
            val cleaned = base
                .replace(Regex("""\s*[\(\[][^)\]]*[\)\]]"""), "")
                .replace('_', ' ')
                .replace(Regex("""\s+"""), " ")
                .trim()
            return cleaned.ifEmpty { base }
        }
    }
}
