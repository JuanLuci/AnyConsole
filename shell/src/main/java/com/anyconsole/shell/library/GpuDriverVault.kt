package com.anyconsole.shell.library

import android.content.Context
import com.anyconsole.core.GpuDriverCheck
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.InputStream
import java.security.MessageDigest
import java.util.zip.ZipFile

/**
 * Custom GPU drivers the user adds (Settings > GPU driver, or the library's
 * "Add"), and which one is in use. A driver is a .zip in the libadrenotools
 * layout: a `meta.json` whose `libraryName` names the Vulkan `.so` next to it,
 * at the zip's root or one folder down. The zips are kept whole in
 * `files/gpu_drivers/<id>.zip`; [id] is a hash of the content.
 *
 * The game screen hands the one in use to the core with ICore.setGpuDriver
 * (API 8), and the core unpacks it in its own files: Android only loads a
 * library from the app's own storage. [active] null is the system driver.
 */
class GpuDriverVault private constructor(context: Context) {

    private val app = context.applicationContext
    private val dir = File(app.filesDir, "gpu_drivers")
    private val prefs = app.getSharedPreferences("gpu_drivers", Context.MODE_PRIVATE)

    data class Entry(
        val id: String,
        /** meta.json "name", else the file name. */
        val name: String,
        /** meta.json "driverVersion" (e.g. "Vulkan 1.3.284"), may be empty. */
        val version: String,
        val size: Long,
        /** Libraries it needs that this phone lacks ([GpuDriverCheck]); empty if it should load. */
        val missing: List<String> = emptyList(),
    )

    private val _entries = MutableStateFlow(load())
    val entries: StateFlow<List<Entry>> = _entries.asStateFlow()

    private val _active = MutableStateFlow(prefs.getString(ACTIVE, null)?.takeIf { id -> _entries.value.any { it.id == id } })
    val active: StateFlow<String?> = _active.asStateFlow()

    fun file(id: String) = File(dir, "$id.zip")

    /** The driver in use, null for the system one. */
    fun activeEntry(): Entry? = _active.value?.let { id -> _entries.value.firstOrNull { it.id == id } }

    fun use(id: String?) {
        val ok = id?.takeIf { want -> _entries.value.any { it.id == want } }
        _active.value = ok
        prefs.edit().apply { if (ok == null) remove(ACTIVE) else putString(ACTIVE, ok) }.apply()
    }

    /**
     * Stores the driver zip read from [input] and puts it in use, unless it
     * cannot load on this phone ([Entry.missing]). Null if it is not a driver
     * (no meta.json with a library that is in the zip).
     */
    @Synchronized
    fun add(input: InputStream, fileName: String): Entry? {
        dir.mkdirs()
        val tmp = File(dir, ".adding")
        val sha = MessageDigest.getInstance("SHA-256")
        tmp.outputStream().use { out ->
            val buf = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                sha.update(buf, 0, n)
                out.write(buf, 0, n)
            }
        }
        var missing = emptyList<String>()
        val meta = runCatching {
            ZipFile(tmp).use { zip -> readMeta(zip)?.also { missing = missingLibraries(zip, it) } }
        }.getOrNull()
        if (meta == null) {
            tmp.delete()
            return null
        }
        val id = sha.digest().take(8).joinToString("") { "%02x".format(it) }
        val target = file(id)
        if (!tmp.renameTo(target)) {
            tmp.copyTo(target, overwrite = true)
            tmp.delete()
        }
        val entry = Entry(
            id = id,
            name = meta.optString("name").ifBlank { fileName.substringBeforeLast('.') },
            version = meta.optString("driverVersion"),
            size = target.length(),
            missing = missing,
        )
        save(_entries.value.filterNot { it.id == id } + entry)
        if (missing.isEmpty()) use(id)
        return entry
    }

    @Synchronized
    fun remove(id: String) {
        file(id).delete()
        save(_entries.value.filterNot { it.id == id })
        if (_active.value == id) use(null)
    }

    private fun load(): List<Entry> = runCatching {
        val arr = JSONArray(prefs.getString(ENTRIES, null) ?: return emptyList())
        (0 until arr.length()).map { i ->
            val o = arr.getJSONObject(i)
            val missing = o.optJSONArray("missing")?.let { a -> (0 until a.length()).map(a::getString) }.orEmpty()
            Entry(o.getString("id"), o.getString("name"), o.optString("version"), o.getLong("size"), missing)
        }.filter { file(it.id).isFile }
    }.getOrDefault(emptyList())

    private fun save(list: List<Entry>) {
        _entries.value = list.sortedBy { it.name.lowercase() }
        val arr = JSONArray()
        for (e in list) {
            arr.put(JSONObject().put("id", e.id).put("name", e.name).put("version", e.version).put("size", e.size).put("missing", JSONArray(e.missing)))
        }
        prefs.edit().putString(ENTRIES, arr.toString()).apply()
    }

    companion object {
        private const val ENTRIES = "entries"
        private const val ACTIVE = "active"
        private const val META = "meta.json"

        @Volatile
        private var instance: GpuDriverVault? = null

        fun get(context: Context): GpuDriverVault =
            instance ?: synchronized(this) { instance ?: GpuDriverVault(context).also { instance = it } }

        /**
         * The driver's meta.json, if [zip] is a driver: meta.json at the root or
         * one folder down, naming a library that sits next to it, and no entry
         * leaving the zip's folder.
         */
        fun readMeta(zip: ZipFile): JSONObject? {
            val names = zip.entries().asSequence().map { it.name }.toList()
            if (names.any { !safe(it) }) return null
            val metaName = metaPath(names) ?: return null
            val meta = runCatching { JSONObject(zip.getInputStream(zip.getEntry(metaName)).use { it.readBytes().decodeToString() }) }.getOrNull() ?: return null
            return meta.takeIf { hasLibrary(names, metaName, it) }
        }

        /**
         * Quick look at a zip's file list (the import, before reading anything):
         * a meta.json at the root or one folder down with a .so next to it.
         * [add] checks the rest.
         */
        fun looksLikeDriver(paths: List<String>): Boolean {
            if (paths.any { !safe(it) }) return false
            val meta = metaPath(paths) ?: return false
            val folder = meta.substringBeforeLast(META)
            return paths.any { it.startsWith(folder) && it.endsWith(".so") && '/' !in it.removePrefix(folder) }
        }
        private fun isMetaName(name: String) =
            name == META || (name.endsWith("/$META") && name.count { it == '/' } == 1)

        private fun metaPath(names: List<String>): String? =
            names.firstOrNull { it == META } ?: names.firstOrNull(::isMetaName)

        private fun hasLibrary(names: List<String>, metaName: String, meta: JSONObject): Boolean {
            val lib = meta.optString("libraryName")
            if (lib.isEmpty() || !lib.endsWith(".so") || '/' in lib) return false
            return metaName.substringBeforeLast(META) + lib in names
        }

        /** [GpuDriverCheck] on the zip: the libraries sit next to meta.json. */
        private fun missingLibraries(zip: ZipFile, meta: JSONObject): List<String> {
            val names = zip.entries().asSequence().map { it.name }.toList()
            val folder = metaPath(names)?.substringBeforeLast(META).orEmpty()
            return GpuDriverCheck.missing(meta.optString("libraryName")) { lib ->
                zip.getEntry(folder + lib)?.let { e -> zip.getInputStream(e).use { it.readBytes() } }
            }
        }

        private fun safe(name: String) = !name.startsWith("/") && name.split('/', '\\').none { it == ".." }
    }
}
