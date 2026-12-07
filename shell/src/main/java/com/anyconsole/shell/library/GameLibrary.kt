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
    /** Outros arquivos do jogo (trilhas de um .cue, discos de um .m3u). */
    val extras: List<Uri> = emptyList(),
    val favorite: Boolean = false,
    /** Caminho da capa (escolhida ou baixada), em `files/covers`; null: a gerada. */
    val cover: String? = null,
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

    fun add(uri: Uri, fileName: String, console: String, coreId: String, extras: List<Uri> = emptyList()): Game {
        for (u in listOf(uri) + extras) {
            try {
                app.contentResolver.takePersistableUriPermission(u, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            } catch (e: SecurityException) {
                // Provedor sem permissão persistente: o jogo abre agora, mas pode
                // deixar de abrir depois de reiniciar o aparelho.
            }
        }
        val game = Game(
            uri = uri,
            fileName = fileName,
            title = cleanTitle(fileName),
            console = console,
            coreId = coreId,
            addedAt = System.currentTimeMillis(),
            extras = extras,
        )
        // Adicionado de novo: fica com o nome, a capa e o favorito que tinha.
        val kept = _games.value.firstOrNull { it.id == game.id }
            ?.let { old -> game.copy(title = old.title, favorite = old.favorite, cover = old.cover, lastPlayedAt = old.lastPlayedAt) }
            ?: game
        update { list -> list.filterNot { it.id == kept.id } + kept }
        return kept
    }

    fun remove(game: Game) {
        update { list -> list.filterNot { it.id == game.id } }
        game.cover?.let { java.io.File(it).delete() }
        for (u in listOf(game.uri) + game.extras) {
            try {
                app.contentResolver.releasePersistableUriPermission(u, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            } catch (e: SecurityException) {
                // já não tinha
            }
        }
    }

    fun setFavorite(game: Game, on: Boolean) = update { list -> list.map { if (it.id == game.id) it.copy(favorite = on) else it } }

    /** Nome que aparece na biblioteca; vazio volta pro do arquivo. */
    fun rename(game: Game, title: String) {
        val t = title.trim().ifEmpty { cleanTitle(game.fileName) }
        update { list -> list.map { if (it.id == game.id) it.copy(title = t) else it } }
    }

    /**
     * Troca a capa do jogo pela imagem [bytes] (reduzida pra caber em
     * [COVER_MAX] px); null volta pra gerada. false: não é uma imagem.
     */
    fun setCover(game: Game, bytes: ByteArray?): Boolean {
        val dir = java.io.File(app.filesDir, "covers").apply { mkdirs() }
        val old = _games.value.firstOrNull { it.id == game.id }?.cover
        var path: String? = null
        if (bytes != null) {
            val bitmap = decodeScaled(bytes) ?: return false
            // Nome novo a cada troca: quem mostra a capa vê que mudou.
            val file = java.io.File(dir, "${coverKey(game)}-${System.currentTimeMillis()}.jpg")
            val ok = runCatching {
                file.outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.JPEG, 90, it) }
            }.getOrDefault(false)
            bitmap.recycle()
            if (!ok) return false
            path = file.path
        }
        update { list -> list.map { if (it.id == game.id) it.copy(cover = path) else it } }
        old?.let { java.io.File(it).delete() }
        return true
    }

    /** A capa de um arquivo de imagem escolhido pelo usuário. */
    fun setCover(game: Game, image: Uri): Boolean {
        val bytes = runCatching { app.contentResolver.openInputStream(image)?.use { Importer.readUpTo(it, 32L * 1024 * 1024) } }.getOrNull()
            ?: return false
        return setCover(game, bytes)
    }

    private fun coverKey(game: Game): String =
        java.security.MessageDigest.getInstance("SHA-1").digest(game.id.toByteArray()).joinToString("") { "%02x".format(it) }.take(16)

    private fun decodeScaled(bytes: ByteArray): android.graphics.Bitmap? {
        val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
        android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        var sample = 1
        while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= COVER_MAX) sample *= 2
        val opts = android.graphics.BitmapFactory.Options().apply { inSampleSize = sample }
        return android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
    }

    /**
     * Baixa as capas que faltam ([Covers]), uma tentativa por jogo (a
     * segunda só com [force]). Bloqueia: chamar fora da interface. Devolve
     * quantas achou.
     */
    fun fetchCovers(games: List<Game>, force: Boolean = false): Int {
        val tried = prefs.getStringSet(KEY_TRIED, emptySet()).orEmpty().toMutableSet()
        var found = 0
        for (g in games) {
            if (g.cover != null && !force) continue
            if (!force && g.id in tried) continue
            val bytes = Covers.fetch(g.console, g.fileName, g.title)
            tried += g.id
            prefs.edit().putStringSet(KEY_TRIED, HashSet(tried)).apply()
            if (bytes != null && setCover(g, bytes)) found++
        }
        return found
    }

    fun markPlayed(game: Game) {
        val now = System.currentTimeMillis()
        update { list -> list.map { if (it.id == game.id) it.copy(lastPlayedAt = now) else it } }
    }

    /** Texto de uma folha (.cue, .m3u...) escolhida pelo usuário; null se grande demais ou ilegível. */
    fun readSheet(uri: Uri): String? = runCatching {
        app.contentResolver.openInputStream(uri)?.use { input ->
            // readNBytes só existe a partir da API 33.
            val out = java.io.ByteArrayOutputStream()
            val buf = ByteArray(8192)
            while (out.size() <= MAX_SHEET) {
                val n = input.read(buf)
                if (n < 0) break
                out.write(buf, 0, n)
            }
            if (out.size() > MAX_SHEET) null else out.toString(Charsets.UTF_8.name())
        }
    }.getOrNull()

    /**
     * Console do arquivo pelo conteúdo, pros formatos que mais de um console
     * usa (`CoreMatch.sniff`); null nos outros ou se não der pra ler.
     */
    fun sniffConsole(uri: Uri, fileName: String, extras: List<Uri> = emptyList()): String? {
        if (CoreMatch.extensionOf(fileName) !in CoreMatch.AMBIGUOUS) return null
        // .cue com as trilhas à mão: o conteúdo da trilha de dados diz mais que o modo dela.
        if (extras.isNotEmpty() && CoreMatch.extensionOf(fileName) == "cue") {
            val sheet = readSheet(uri)
            if (sheet != null) {
                val byName = extras.associateBy { displayName(it).lowercase() }
                val found = runCatching {
                    CoreMatch.sniffCueData(sheet) { name ->
                        byName[name.substringAfterLast('/').substringAfterLast('\\').lowercase()]?.let { track -> { offset: Long, n: Int -> readAt(track, offset, n) } }
                    }
                }.getOrNull()
                if (found != null) return found
            }
        }
        return runCatching {
            app.contentResolver.openFileDescriptor(uri, "r")?.use { pfd ->
                java.io.FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                    CoreMatch.sniff(fileName) { offset, n ->
                        val buf = java.nio.ByteBuffer.allocate(n)
                        var pos = offset
                        while (buf.hasRemaining()) {
                            val r = ch.read(buf, pos)
                            if (r < 0) break
                            pos += r
                        }
                        if (buf.hasRemaining()) null else buf.array()
                    }
                }
            }
        }.getOrNull()
    }

    /** [n] bytes de [uri] a partir de [offset]; null se o arquivo acaba antes ou não abre. */
    private fun readAt(uri: Uri, offset: Long, n: Int): ByteArray? = runCatching {
        app.contentResolver.openFileDescriptor(uri, "r")?.use { pfd ->
            java.io.FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                val buf = java.nio.ByteBuffer.allocate(n)
                var pos = offset
                while (buf.hasRemaining()) {
                    val r = ch.read(buf, pos)
                    if (r < 0) break
                    pos += r
                }
                if (buf.hasRemaining()) null else buf.array()
            }
        }
    }.getOrNull()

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
                    extras = o.optJSONArray("extras")?.let { a -> (0 until a.length()).map { Uri.parse(a.getString(it)) } }
                        ?: emptyList(),
                    favorite = o.optBoolean("favorite"),
                    cover = o.optString("cover").takeIf { it.isNotEmpty() && java.io.File(it).isFile },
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
                    .apply { g.lastPlayedAt?.let { put("lastPlayedAt", it) } }
                    .apply { if (g.extras.isNotEmpty()) put("extras", JSONArray(g.extras.map { it.toString() })) }
                    .apply { if (g.favorite) put("favorite", true) }
                    .apply { g.cover?.let { put("cover", it) } },
            )
        }
        prefs.edit().putString(KEY, arr.toString()).apply()
    }

    companion object {
        private const val KEY = "games"
        /** Jogos que já tentaram baixar capa. */
        private const val KEY_TRIED = "covers_tried"
        /** Lado maior da capa guardada. */
        private const val COVER_MAX = 512
        /** Folhas de verdade têm poucos KB; um "cue" de MBs não é folha. */
        private const val MAX_SHEET = 256 * 1024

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
