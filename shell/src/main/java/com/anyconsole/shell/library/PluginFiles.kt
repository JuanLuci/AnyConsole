package com.anyconsole.shell.library

import android.content.Context
import android.net.Uri
import android.os.Bundle
import com.anyconsole.core.AppFilesProvider
import com.anyconsole.core.CoreFilesBridge
import java.io.FileNotFoundException

/**
 * The files of a core plugin (`system`, `saves`), through its
 * [CoreFilesBridge]. Paths relative to the plugin's folder ("saves/game.srm").
 */
object PluginFiles {

    /** A file: relative path and size. */
    data class Entry(val path: String, val size: Long)

    private fun uri(pkg: String, id: String, children: Boolean = false): Uri =
        Uri.Builder().scheme("content").authority(CoreFilesBridge.authority(pkg)).path(id)
            .apply { if (children) appendQueryParameter("children", "1") }.build()

    private fun id(path: String) = if (path.isEmpty()) AppFilesProvider.ROOT_ID else "${AppFilesProvider.ROOT_ID}/$path"

    /** The files inside [dir], in all subfolders. Empty if the plugin doesn't respond. */
    fun list(context: Context, pkg: String, dir: String): List<Entry> {
        val out = ArrayList<Entry>()
        fun walk(path: String) {
            val c = runCatching { context.contentResolver.query(uri(pkg, id(path), children = true), null, null, null, null) }.getOrNull()
                ?: return
            c.use {
                while (it.moveToNext()) {
                    val name = it.getString(1)
                    val child = if (path.isEmpty()) name else "$path/$name"
                    if (it.getInt(2) == 1) walk(child) else out += Entry(child, it.getLong(3))
                }
            }
        }
        walk(dir)
        return out
    }

    fun read(context: Context, pkg: String, path: String): ByteArray? = runCatching {
        context.contentResolver.openInputStream(uri(pkg, id(path)))?.use { it.readBytes() }
    }.getOrNull()

    /** Writes [bytes] to [path], creating any missing folders. */
    fun write(context: Context, pkg: String, path: String, bytes: ByteArray) {
        val resolver = context.contentResolver
        var dir = AppFilesProvider.ROOT_ID
        for (part in path.split('/').dropLast(1)) {
            val exists = resolver.query(uri(pkg, dir, children = true), null, null, null, null)?.use { c ->
                var found = false
                while (c.moveToNext()) if (c.getString(1) == part && c.getInt(2) == 1) found = true
                found
            } ?: throw FileNotFoundException("o core $pkg não respondeu")
            dir = if (exists) {
                "$dir/$part"
            } else {
                val extras = Bundle().apply {
                    putString(CoreFilesBridge.EXTRA_NAME, part)
                    putBoolean(CoreFilesBridge.EXTRA_DIR, true)
                }
                resolver.call(Uri.parse("content://${CoreFilesBridge.authority(pkg)}"), CoreFilesBridge.CREATE, dir, extras)
                    ?.getString(CoreFilesBridge.EXTRA_ID) ?: throw FileNotFoundException("não deu pra criar $part")
            }
        }
        val file = "$dir/${path.substringAfterLast('/')}"
        // "wt": the bridge's ParcelFileDescriptor creates the file and truncates what was there.
        resolver.openOutputStream(uri(pkg, file), "wt")?.use { it.write(bytes) }
            ?: throw FileNotFoundException("não deu pra gravar $file")
    }
}
