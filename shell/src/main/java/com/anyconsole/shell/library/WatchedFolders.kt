package com.anyconsole.shell.library

import android.content.Context
import android.content.SharedPreferences
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/**
 * A folder added with "Folder": scanned again for new games when the app opens.
 * [uri]: the tree picked by the user; [missing]: gone, or its permission lost, on the last scan.
 */
data class WatchedFolder(val uri: String, val name: String, val missing: Boolean = false)

/**
 * The decisions of the quiet rescan, without Android: which folders are kept,
 * which games found are new. Tested on the PC.
 */
object FolderWatch {

    /** [list] with [folder]: one entry per folder; adding it again refreshes its name and clears [WatchedFolder.missing]. */
    fun added(list: List<WatchedFolder>, folder: WatchedFolder): List<WatchedFolder> {
        val i = list.indexOfFirst { it.uri == folder.uri }
        return if (i < 0) list + folder else list.toMutableList().also { it[i] = folder.copy(missing = false) }
    }

    /**
     * The same file seen through different folders: `content://a/tree/T/document/D`
     * (from a picked folder) and `content://a/document/D` (picked alone) are the
     * same document D. Other URIs stay as they are.
     */
    fun documentKey(uri: String): String {
        val doc = uri.indexOf("/document/")
        if (!uri.startsWith("content://") || doc < 0) return uri
        val authority = uri.removePrefix("content://").substringBefore('/')
        return "content://$authority${uri.substring(doc)}"
    }

    /**
     * Of the games [found] by a quiet rescan (their ids), those to add: not in
     * the [library] already, not [removed] by the user, each once.
     */
    fun fresh(found: List<String>, library: Collection<String>, removed: Set<String>): List<String> {
        val skip = HashSet<String>()
        library.mapTo(skip, ::documentKey)
        removed.mapTo(skip, ::documentKey)
        return found.filter { skip.add(documentKey(it)) }
    }

    /**
     * A file a quiet rescan read and found not to be a game: a BIOS, or a .bin
     * whose content names no console. Not read again while its [size] stays
     * (and, for a .bin, while [CoreMatch.SNIFF_VERSION] stays: [decodeChecked]).
     */
    data class Checked(val size: Long, val bios: Boolean)

    /** What a quiet rescan found in one folder: the [games] to add and what it learned about the others. */
    class Found<T>(val games: List<GameFiles.Group<FolderScan.Entry<T>>>, val learned: Map<String, Checked>)

    /**
     * The quiet rescan of one folder's [files], deciding from the listing what
     * needs reading. Files [known] (keys of the library's games, their extras
     * and removed games, see [documentKey]) and files [checked] before with the
     * same size are not read: no BIOS check ([isBios]), no console check
     * ([knownConsole]). Sheets are still [read], so a new track doesn't become a
     * game of its own. [opens]: some installed core opens that file name.
     */
    fun <T> quietScan(
        files: List<FolderScan.Entry<T>>,
        key: (T) -> String,
        known: Set<String>,
        checked: Map<String, Checked>,
        opens: (String) -> Boolean,
        isBios: (FolderScan.Entry<T>) -> Boolean,
        knownConsole: (FolderScan.Entry<T>) -> Boolean,
        read: (T) -> String?,
    ): Found<T> {
        val learned = HashMap<String, Checked>()
        fun memo(e: FolderScan.Entry<T>): Checked? = checked[key(e.ref)]?.takeIf { e.size >= 0 && it.size == e.size }
        fun skipsReading(e: FolderScan.Entry<T>) = key(e.ref) in known || memo(e) != null
        val rest = ArrayList<FolderScan.Entry<T>>()
        for (f in files) {
            // A BIOS is never a game, and never a track of one.
            if (memo(f)?.bios == true) continue
            if (!skipsReading(f) && Bios.isCandidate(f.name, f.size) && isBios(f)) {
                if (f.size >= 0) learned[key(f.ref)] = Checked(f.size, bios = true)
                continue
            }
            rest += f
        }
        val games = FolderScan.games(
            rest,
            opens = opens,
            knownConsole = { e ->
                // Already in the library, removed, or seen to name no console: fresh drops it either way.
                if (skipsReading(e)) {
                    false
                } else {
                    knownConsole(e).also { if (!it && e.size >= 0) learned[key(e.ref)] = Checked(e.size, bios = false) }
                }
            },
            read = read,
        )
        return Found(games.filter { key(it.main.ref) !in known }, learned)
    }

    /**
     * The memory of [Checked] files, with the [CoreMatch.SNIFF_VERSION] that
     * found the .bin files to name no console.
     */
    fun encodeChecked(checked: Map<String, Checked>, version: Int = CoreMatch.SNIFF_VERSION): String {
        val files = JSONObject()
        for ((k, c) in checked) files.put(k, JSONObject().put("size", c.size).apply { if (c.bios) put("bios", true) })
        return JSONObject().put(CHECKED_VERSION, version).put(CHECKED_FILES, files).toString()
    }

    /**
     * What [encodeChecked] wrote. Files that named no console are dropped when
     * the memory comes from another [version] of the rules (or from before the
     * rules had one), so they are read again; BIOS files stay. The first
     * format was the files alone, without the version.
     */
    fun decodeChecked(raw: String?, version: Int = CoreMatch.SNIFF_VERSION): Map<String, Checked> {
        if (raw.isNullOrEmpty()) return emptyMap()
        return try {
            val root = JSONObject(raw)
            val files = root.optJSONObject(CHECKED_FILES)
            val o = files ?: root
            val sameRules = files != null && root.optInt(CHECKED_VERSION, 0) == version
            o.keys().asSequence().mapNotNull { k ->
                val c = o.optJSONObject(k) ?: return@mapNotNull null
                if (!c.has("size")) return@mapNotNull null
                val bios = c.optBoolean("bios")
                if (!bios && !sameRules) return@mapNotNull null
                k to Checked(c.optLong("size", -1), bios)
            }.toMap()
        } catch (e: JSONException) {
            emptyMap()
        }
    }

    // A key of the first format is a document's content:// URI, never "files".
    private const val CHECKED_VERSION = "version"
    private const val CHECKED_FILES = "files"

    fun encode(list: List<WatchedFolder>): String = JSONArray().apply {
        for (f in list) put(JSONObject().put("uri", f.uri).put("name", f.name).apply { if (f.missing) put("missing", true) })
    }.toString()

    /** What [encode] wrote; something unreadable is an empty list, not a crash. */
    fun decode(raw: String?): List<WatchedFolder> {
        if (raw.isNullOrEmpty()) return emptyList()
        return try {
            val arr = JSONArray(raw)
            (0 until arr.length()).mapNotNull { i ->
                val o = arr.optJSONObject(i) ?: return@mapNotNull null
                val uri = o.optString("uri").takeIf { it.isNotEmpty() } ?: return@mapNotNull null
                WatchedFolder(uri, o.optString("name").ifEmpty { uri }, o.optBoolean("missing"))
            }.distinctBy { it.uri }
        } catch (e: JSONException) {
            emptyList()
        }
    }
}

/**
 * The folders the app watches and the games the user removed from them, in
 * their own preferences file.
 */
class WatchedFolders(private val prefs: SharedPreferences) {

    private val _folders = MutableStateFlow(FolderWatch.decode(prefs.getString(KEY_FOLDERS, null)))
    val folders: StateFlow<List<WatchedFolder>> = _folders.asStateFlow()

    /** Games removed from the library while a folder was watched: a quiet rescan leaves them out. */
    val removed: Set<String> get() = prefs.getStringSet(KEY_REMOVED, emptySet()).orEmpty()

    /** Files a quiet rescan found not to be games ([FolderWatch.Checked]), by [FolderWatch.documentKey]. */
    val checked: Map<String, FolderWatch.Checked> get() = FolderWatch.decodeChecked(prefs.getString(KEY_CHECKED, null))

    /** After a rescan: what it [learned], over what is still [seen] in the folders. */
    @Synchronized
    fun setChecked(seen: Set<String>, learned: Map<String, FolderWatch.Checked>) {
        val next = checked.filterKeys { it in seen } + learned
        prefs.edit().putString(KEY_CHECKED, FolderWatch.encodeChecked(next)).apply()
    }

    @Synchronized
    fun add(uri: String, name: String) = save(FolderWatch.added(_folders.value, WatchedFolder(uri, name)))

    /** Stops watching [uri]; its games stay in the library. */
    @Synchronized
    fun remove(uri: String) {
        val next = _folders.value.filterNot { it.uri == uri }
        save(next)
        // With nothing watched, nothing can bring a removed game back by itself.
        if (next.isEmpty()) prefs.edit().remove(KEY_REMOVED).remove(KEY_CHECKED).apply()
    }

    @Synchronized
    fun setMissing(uri: String, missing: Boolean) {
        val list = _folders.value
        if (list.none { it.uri == uri && it.missing != missing }) return
        save(list.map { if (it.uri == uri) it.copy(missing = missing) else it })
    }

    /** The user removed [gameId] from the library. */
    @Synchronized
    fun noteRemoved(gameId: String) {
        if (_folders.value.isEmpty()) return
        prefs.edit().putStringSet(KEY_REMOVED, HashSet(removed + FolderWatch.documentKey(gameId))).apply()
    }

    /** The user added [gameId] again: a quiet rescan may find it from now on. */
    @Synchronized
    fun forgetRemoved(gameId: String) {
        val key = FolderWatch.documentKey(gameId)
        val now = removed
        if (key !in now) return
        prefs.edit().putStringSet(KEY_REMOVED, HashSet(now - key)).apply()
    }

    private fun save(list: List<WatchedFolder>) {
        _folders.value = list
        prefs.edit().putString(KEY_FOLDERS, FolderWatch.encode(list)).apply()
    }

    companion object {
        private const val KEY_FOLDERS = "folders"
        private const val KEY_REMOVED = "removed"
        private const val KEY_CHECKED = "checked"

        @Volatile
        private var instance: WatchedFolders? = null

        fun get(context: Context): WatchedFolders = instance ?: synchronized(this) {
            instance ?: WatchedFolders(context.applicationContext.getSharedPreferences("watched_folders", Context.MODE_PRIVATE)).also { instance = it }
        }
    }
}
