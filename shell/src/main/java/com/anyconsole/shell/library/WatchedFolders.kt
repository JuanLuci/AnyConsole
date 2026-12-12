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

    @Synchronized
    fun add(uri: String, name: String) = save(FolderWatch.added(_folders.value, WatchedFolder(uri, name)))

    /** Stops watching [uri]; its games stay in the library. */
    @Synchronized
    fun remove(uri: String) {
        val next = _folders.value.filterNot { it.uri == uri }
        save(next)
        // With nothing watched, nothing can bring a removed game back by itself.
        if (next.isEmpty()) prefs.edit().remove(KEY_REMOVED).apply()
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

        @Volatile
        private var instance: WatchedFolders? = null

        fun get(context: Context): WatchedFolders = instance ?: synchronized(this) {
            instance ?: WatchedFolders(context.applicationContext.getSharedPreferences("watched_folders", Context.MODE_PRIVATE)).also { instance = it }
        }
    }
}
