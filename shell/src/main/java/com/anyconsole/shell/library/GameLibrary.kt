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

/** A game the user added to the library. */
data class Game(
    val uri: Uri,
    val fileName: String,
    val title: String,
    val console: String,
    /** [com.anyconsole.shell.CoreInfo.id] of the core chosen to open this game. */
    val coreId: String,
    val addedAt: Long,
    val lastPlayedAt: Long? = null,
    /** The game's other files (tracks of a .cue, discs of a .m3u). */
    val extras: List<Uri> = emptyList(),
    val favorite: Boolean = false,
    /** Path of the cover (picked or downloaded), in `files/covers`; null: the generated one. */
    val cover: String? = null,
) {
    val id: String get() = uri.toString()
    val extension: String get() = fileName.substringAfterLast('.', "").lowercase()
}

/**
 * Games added by the user. The shell keeps the persistent read permission
 * for each URI, so the game can still be opened after restarting the app.
 *
 * Small enough to fit in SharedPreferences as JSON; when the
 * library grows (folder scanning, covers), this becomes a database.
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
                // Provider without persistent permission: the game opens now, but may
                // stop opening after the device restarts.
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
        // Added again: keeps the name, cover and favorite it had.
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
                // didn't have it anymore
            }
        }
    }

    fun setFavorite(game: Game, on: Boolean) = update { list -> list.map { if (it.id == game.id) it.copy(favorite = on) else it } }

    /** Name shown in the library; empty goes back to the file's. */
    fun rename(game: Game, title: String) {
        val t = title.trim().ifEmpty { cleanTitle(game.fileName) }
        update { list -> list.map { if (it.id == game.id) it.copy(title = t) else it } }
    }

    /**
     * Replaces the game's cover with the image [bytes] (scaled down to fit in
     * [COVER_MAX] px); null goes back to the generated one. false: not an image.
     */
    fun setCover(game: Game, bytes: ByteArray?): Boolean {
        val dir = java.io.File(app.filesDir, "covers").apply { mkdirs() }
        val old = _games.value.firstOrNull { it.id == game.id }?.cover
        var path: String? = null
        if (bytes != null) {
            val bitmap = decodeScaled(bytes) ?: return false
            // New name on each change: whoever shows the cover sees that it changed.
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

    /** The cover from an image file picked by the user. */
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
     * Downloads the missing covers ([Covers]), one attempt per game (a
     * second one only with [force]). Blocking: call off the UI thread. Returns
     * how many it found.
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

    /** Text of a sheet (.cue, .m3u...) picked by the user; null if too large or unreadable. */
    fun readSheet(uri: Uri): String? = runCatching {
        app.contentResolver.openInputStream(uri)?.use { input ->
            // readNBytes only exists from API 33 on.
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
     * Console of the file by content, for formats used by more than one console
     * (`CoreMatch.sniff`); null for the others or if it can't be read.
     */
    fun sniffConsole(uri: Uri, fileName: String, extras: List<Uri> = emptyList()): String? {
        if (CoreMatch.extensionOf(fileName) !in CoreMatch.AMBIGUOUS) return null
        // .cue with the tracks at hand: the data track's content says more than its mode.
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

    /**
     * Games put on the wrong console before their format was read by content
     * ([CoreMatch.RECHECK]: a Wii .rvz went to the GameCube) move to the
     * console the file says, with a core of it. Reads the files: off the main thread.
     */
    fun recheckConsoles(cores: List<com.anyconsole.shell.CoreInfo>) {
        val moved = _games.value.mapNotNull { g ->
            if (g.extension !in CoreMatch.RECHECK) return@mapNotNull null
            val console = sniffConsole(g.uri, g.fileName) ?: return@mapNotNull null
            if (console == g.console) return@mapNotNull null
            val core = CoreMatch.candidates(g.fileName, cores, console).firstOrNull { it.console == console }
                ?: return@mapNotNull null
            g.id to (console to core.id)
        }.toMap()
        if (moved.isEmpty()) return
        update { list -> list.map { g -> moved[g.id]?.let { (console, core) -> g.copy(console = console, coreId = core) } ?: g } }
    }

    /** [n] bytes of [uri] starting at [offset]; null if the file ends earlier or doesn't open. */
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
        /** Games that have already tried downloading a cover. */
        private const val KEY_TRIED = "covers_tried"
        /** Longer side of the stored cover. */
        private const val COVER_MAX = 512
        /** Real sheets are a few KB; a "cue" of several MB isn't a sheet. */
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
