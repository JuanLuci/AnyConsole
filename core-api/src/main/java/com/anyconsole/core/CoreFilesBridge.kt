// SPDX-License-Identifier: MIT
package com.anyconsole.core

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.Bundle
import android.os.ParcelFileDescriptor
import java.io.File
import java.io.FileNotFoundException

/**
 * A core plugin's files (BIOS in `system`, `saves`) for the shell to
 * show inside the AnyConsole location in the Files app, instead of each
 * plugin showing up as a separate location.
 *
 * Only the shell calls it ([CallerCheck]). Authority `<package>.files`; the ids are
 * those of [AppFilesProvider] ("app", "app/system/bios.bin"):
 * - `query(content://<package>.files/<id>)`: the file itself, or its children
 *   with `?children=1`, in the [COLUMNS] columns.
 * - `openFile`: opens the file in the requested mode.
 * - `call(CREATE | DELETE | RENAME, id, extras)`: returns the new id in [EXTRA_ID].
 */
open class CoreFilesBridge : ContentProvider() {

    /** Folders that always exist, even when empty. */
    protected open val folders: List<String> get() = listOf("system", "saves")

    private val caller by lazy { CallerCheck(requireNotNull(context)) }

    private val base: File
        get() = requireNotNull(context).filesDir.canonicalFile.also { b -> folders.forEach { File(b, it).mkdirs() } }

    override fun onCreate(): Boolean = true

    private fun fileOf(id: String): File =
        AppFilesProvider.resolve(base, id) ?: throw FileNotFoundException("outside the core's folder: $id")

    private fun idOf(uri: Uri): String = uri.path.orEmpty().removePrefix("/").ifEmpty { AppFilesProvider.ROOT_ID }

    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, args: Array<out String>?, sort: String?): Cursor {
        caller.enforce()
        val f = fileOf(idOf(uri))
        val b = base
        val c = MatrixCursor(COLUMNS)
        val files = if (uri.getQueryParameter("children") == "1") f.listFiles()?.sortedBy { it.name.lowercase() }.orEmpty() else listOf(f)
        for (x in files) {
            c.addRow(arrayOf(AppFilesProvider.docId(b, x), x.name, if (x.isDirectory) 1 else 0, if (x.isFile) x.length() else 0L, x.lastModified(), if (x.canWrite()) 1 else 0))
        }
        return c
    }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        caller.enforce()
        return ParcelFileDescriptor.open(fileOf(idOf(uri)), ParcelFileDescriptor.parseMode(mode))
    }

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
        caller.enforce()
        val f = fileOf(arg ?: throw FileNotFoundException("no id"))
        val b = base
        val out = when (method) {
            CREATE -> {
                val name = AppFilesProvider.safeName(extras?.getString(EXTRA_NAME).orEmpty()) ?: throw FileNotFoundException("invalid name")
                var target = File(f, name)
                var n = 1
                while (target.exists()) {
                    val stem = name.substringBeforeLast('.', name)
                    val ext = name.substringAfterLast('.', "").let { if (it.isEmpty() || it == name) "" else ".$it" }
                    target = File(f, "$stem ($n)$ext")
                    n++
                }
                val ok = if (extras?.getBoolean(EXTRA_DIR) == true) target.mkdir() else target.createNewFile()
                if (!ok) throw FileNotFoundException("could not create ${target.name}")
                target
            }
            DELETE -> {
                if (f == b) throw FileNotFoundException("the root cannot be deleted")
                if (!f.deleteRecursively()) throw FileNotFoundException("could not delete ${f.name}")
                f
            }
            RENAME -> {
                val name = AppFilesProvider.safeName(extras?.getString(EXTRA_NAME).orEmpty()) ?: throw FileNotFoundException("invalid name")
                if (f == b) throw FileNotFoundException("the root cannot be renamed")
                val to = File(f.parentFile, name)
                if (to.exists() || !f.renameTo(to)) throw FileNotFoundException("could not rename to $name")
                to
            }
            else -> throw IllegalArgumentException("unknown method: $method")
        }
        return Bundle().apply { putString(EXTRA_ID, AppFilesProvider.docId(b, out)) }
    }

    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, args: Array<out String>?): Int = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<out String>?): Int = 0

    companion object {
        const val CREATE = "create"
        const val DELETE = "delete"
        const val RENAME = "rename"
        const val EXTRA_NAME = "name"
        const val EXTRA_DIR = "dir"
        const val EXTRA_ID = "id"

        /** id, name, is a folder (0/1), size, modified, writable (0/1). */
        val COLUMNS = arrayOf("id", "name", "dir", "size", "modified", "writable")

        fun authority(packageName: String) = "$packageName.files"
    }
}
