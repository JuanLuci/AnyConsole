package com.anyconsole.shell.library

import android.content.Context
import android.util.Log
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.store.CoreStore
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Every BIOS the user adds is stored here (`files/bios`), besides going
 * to the console's cores. A core installed later gets the ones already
 * stored ([sync]), without the user adding them again.
 */
class BiosVault private constructor(context: Context) {

    private val app = context.applicationContext
    private val dir = File(app.filesDir, "bios")
    private val prefs = app.getSharedPreferences("bios", Context.MODE_PRIVATE)

    /** A stored BIOS. [installed]: stamp of each core that has already received it ([stamp]). */
    data class Entry(
        val path: String,
        /** For display: "PS2", "Saturn"... */
        val console: String,
        val consoles: Set<String>,
        val size: Long,
        val installed: Set<String> = emptySet(),
    )

    private val _entries = MutableStateFlow(load())
    val entries: StateFlow<List<Entry>> = _entries.asStateFlow()

    /** Stores (or replaces) the BIOS of [match]. */
    @Synchronized
    fun keep(match: Bios.Match, bytes: ByteArray) {
        File(dir, match.path).apply { parentFile?.mkdirs() }.writeBytes(bytes)
        val old = _entries.value.firstOrNull { it.path == match.path }
        // New content: the cores need to receive it again.
        val entry = Entry(match.path, match.console, match.consoles, bytes.size.toLong(), if (old?.size == bytes.size.toLong()) old.installed else emptySet())
        save(_entries.value.filterNot { it.path == match.path } + entry)
    }

    @Synchronized
    fun remove(path: String) {
        File(dir, path).delete()
        save(_entries.value.filterNot { it.path == path })
    }

    /**
     * Installs [bytes] (the BIOS at [path]) into the [targets] cores. Returns the
     * names of those that received it. Downloaded cores share a single `system` folder.
     */
    fun install(path: String, bytes: ByteArray, targets: List<CoreInfo>): List<String> {
        val done = ArrayList<String>()
        val stamps = HashSet<String>()
        var wroteShared = false
        for (core in targets) {
            val ok = runCatching {
                if (core.runtimeId != null) {
                    if (!wroteShared) {
                        File(CoreStore.systemDir(app), path).apply { parentFile?.mkdirs() }.writeBytes(bytes)
                        wroteShared = true
                    }
                } else {
                    PluginFiles.write(app, core.packageName, "system/$path", bytes)
                }
            }.onFailure { Log.w(TAG, "BIOS $path em ${core.label}", it) }.isSuccess
            if (ok) {
                done += core.label.removePrefix("AnyConsole ")
                stamps += stamp(core)
            }
        }
        markInstalled(path, stamps)
        return done.distinct()
    }

    /**
     * Copies the stored BIOS files to the [cores] that don't have them yet. Returns
     * "console: core, core" for each one copied, for the notice.
     */
    fun sync(cores: List<CoreInfo>): List<String> {
        val out = ArrayList<String>()
        for (e in _entries.value) {
            val missing = cores.filter { it.console in e.consoles && stamp(it) !in e.installed }
            if (missing.isEmpty()) continue
            // Downloaded core: there is a single folder; if the file is already there, just mark it.
            val sharedHas = File(CoreStore.systemDir(app), e.path).length() == e.size
            val already = if (sharedHas) missing.filter { it.runtimeId != null } else emptyList()
            markInstalled(e.path, already.map(::stamp).toSet())
            val todo = missing - already.toSet()
            if (todo.isEmpty()) continue
            val bytes = runCatching { File(dir, e.path).readBytes() }.getOrNull() ?: continue
            val done = install(e.path, bytes, todo)
            if (done.isNotEmpty()) out += "${e.console}: ${done.joinToString(", ")}"
        }
        return out
    }

    /**
     * A core's stamp, to know whether it has already received it: the id and, for
     * plugins, when it was installed (reinstalling wipes its `system` folder).
     */
    private fun stamp(core: CoreInfo): String {
        if (core.runtimeId != null) return core.id
        val at = runCatching { app.packageManager.getPackageInfo(core.packageName, 0).firstInstallTime }.getOrDefault(0L)
        return "${core.id}@$at"
    }

    @Synchronized
    private fun markInstalled(path: String, stamps: Set<String>) {
        if (stamps.isEmpty()) return
        save(_entries.value.map { if (it.path == path) it.copy(installed = it.installed + stamps) else it })
    }

    private fun load(): List<Entry> = runCatching {
        val arr = JSONArray(prefs.getString(KEY, null) ?: return emptyList())
        (0 until arr.length()).map { i ->
            val o = arr.getJSONObject(i)
            Entry(
                path = o.getString("path"),
                console = o.getString("console"),
                consoles = o.getJSONArray("consoles").let { a -> (0 until a.length()).map(a::getString).toSet() },
                size = o.getLong("size"),
                installed = o.optJSONArray("installed")?.let { a -> (0 until a.length()).map(a::getString).toSet() }.orEmpty(),
            )
        }.filter { File(dir, it.path).isFile }
    }.getOrDefault(emptyList())

    private fun save(list: List<Entry>) {
        _entries.value = list.sortedBy { it.console + it.path }
        val arr = JSONArray()
        for (e in list) {
            arr.put(
                JSONObject()
                    .put("path", e.path)
                    .put("console", e.console)
                    .put("consoles", JSONArray(e.consoles.toList()))
                    .put("size", e.size)
                    .put("installed", JSONArray(e.installed.toList())),
            )
        }
        prefs.edit().putString(KEY, arr.toString()).apply()
    }

    companion object {
        private const val TAG = "BiosVault"
        private const val KEY = "entries"

        /**
         * Consoles whose cores don't run without a BIOS, with the display name.
         * The others have an optional BIOS (or emulate their own).
         */
        val REQUIRED = mapOf(
            "ps2" to "PS2",
            "saturn" to "Saturn",
            "pcfx" to "PC-FX",
            "neocd" to "Neo Geo CD",
            "lynx" to "Atari Lynx",
            "coleco" to "ColecoVision",
        )

        @Volatile
        private var instance: BiosVault? = null

        fun get(context: Context): BiosVault =
            instance ?: synchronized(this) { instance ?: BiosVault(context).also { instance = it } }
    }
}
