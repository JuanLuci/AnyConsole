// SPDX-License-Identifier: MIT
package com.anyconsole.core

import android.content.Context
import android.content.pm.ProviderInfo
import android.database.Cursor
import android.database.MatrixCursor
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.provider.DocumentsContract.Root
import android.provider.DocumentsProvider
import android.webkit.MimeTypeMap
import java.io.File
import java.io.FileNotFoundException

/**
 * Shows the app's files in the Android picker and Files app, like
 * Termux does: the [baseDir] folder (by default the app's `files/`) shows up as a
 * location with the app's name, and BIOS, games and saves can be copied in or
 * out without root and without `adb`.
 *
 * Declared in the manifest with the authority `<applicationId>.documents`
 * (`libretro-host` already declares it in the libretro plugins; the shell in its own).
 * Only the system calls it (MANAGE_DOCUMENTS permission), and nothing leaves [baseDir].
 */
open class AppFilesProvider : DocumentsProvider() {

    /** Folder shown. Subfolders listed in [folders] are created on the first query. */
    protected open val baseDir: File get() = requireContext().filesDir

    /** Folders that always show up, even when empty (e.g. "system" for BIOS). */
    protected open val folders: List<String> get() = emptyList()

    /** Second line of the location in the Files app. */
    protected open fun summary(context: Context): String? = null

    /** Name of the location in the Files app (by default the app's name). */
    protected open fun title(context: Context): String = context.applicationInfo.loadLabel(context.packageManager).toString()

    protected lateinit var authority: String
        private set

    override fun attachInfo(context: Context, info: ProviderInfo) {
        authority = info.authority
        super.attachInfo(context, info)
    }

    override fun onCreate(): Boolean = true

    protected val base: File get() = baseDir.canonicalFile.also { b -> folders.forEach { File(b, it).mkdirs() } }

    override fun queryRoots(projection: Array<out String>?): Cursor {
        val c = MatrixCursor(projection ?: ROOT_COLUMNS)
        val ctx = requireContext()
        val b = base
        c.newRow().apply {
            add(Root.COLUMN_ROOT_ID, ROOT_ID)
            add(Root.COLUMN_DOCUMENT_ID, docId(b, b))
            add(Root.COLUMN_TITLE, title(ctx))
            add(Root.COLUMN_SUMMARY, summary(ctx))
            add(Root.COLUMN_FLAGS, Root.FLAG_SUPPORTS_CREATE or Root.FLAG_LOCAL_ONLY or Root.FLAG_SUPPORTS_IS_CHILD)
            add(Root.COLUMN_ICON, ctx.applicationInfo.icon)
            add(Root.COLUMN_AVAILABLE_BYTES, b.freeSpace)
            add(Root.COLUMN_MIME_TYPES, "*/*")
        }
        return c
    }

    override fun queryDocument(documentId: String, projection: Array<out String>?): Cursor {
        val c = MatrixCursor(projection ?: DOC_COLUMNS)
        addRow(c, fileOf(documentId))
        return c
    }

    override fun queryChildDocuments(parentDocumentId: String, projection: Array<out String>?, sortOrder: String?): Cursor {
        val dir = fileOf(parentDocumentId)
        val c = MatrixCursor(projection ?: DOC_COLUMNS)
        dir.listFiles()?.sortedBy { it.name.lowercase() }?.forEach { addRow(c, it) }
        c.setNotificationUri(requireContext().contentResolver, DocumentsContract.buildChildDocumentsUri(authority, parentDocumentId))
        return c
    }

    override fun openDocument(documentId: String, mode: String, signal: CancellationSignal?): ParcelFileDescriptor {
        val f = fileOf(documentId)
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.parseMode(mode))
    }

    override fun createDocument(parentDocumentId: String, mimeType: String, displayName: String): String {
        val dir = fileOf(parentDocumentId)
        val name = safeName(displayName) ?: throw FileNotFoundException("invalid name: $displayName")
        var f = File(dir, name)
        // Duplicate name: "x (1).bin", as Android itself does.
        var n = 1
        while (f.exists()) {
            val stem = name.substringBeforeLast('.', name)
            val ext = name.substringAfterLast('.', "").let { if (it.isEmpty() || it == name) "" else ".$it" }
            f = File(dir, "$stem ($n)$ext")
            n++
        }
        val ok = if (mimeType == Document.MIME_TYPE_DIR) f.mkdir() else f.createNewFile()
        if (!ok) throw FileNotFoundException("could not create ${f.name}")
        notifyChildren(dir)
        return docId(base, f)
    }

    override fun deleteDocument(documentId: String) {
        val f = fileOf(documentId)
        if (f == base) throw FileNotFoundException("the root cannot be deleted")
        if (!f.deleteRecursively()) throw FileNotFoundException("could not delete ${f.name}")
        f.parentFile?.let { notifyChildren(it) }
    }

    override fun renameDocument(documentId: String, displayName: String): String {
        val f = fileOf(documentId)
        val name = safeName(displayName) ?: throw FileNotFoundException("invalid name: $displayName")
        if (f == base) throw FileNotFoundException("the root cannot be renamed")
        val to = File(f.parentFile, name)
        if (to.exists() || !f.renameTo(to)) throw FileNotFoundException("could not rename to $name")
        f.parentFile?.let { notifyChildren(it) }
        return docId(base, to)
    }

    override fun isChildDocument(parentDocumentId: String, documentId: String): Boolean = runCatching {
        val parent = fileOf(parentDocumentId)
        val child = fileOf(documentId)
        child.path.startsWith(parent.path + File.separator)
    }.getOrDefault(false)

    override fun getDocumentType(documentId: String): String = mimeOf(fileOf(documentId))

    protected fun fileOf(documentId: String): File =
        resolve(base, documentId) ?: throw FileNotFoundException("outside the app's folder: $documentId")

    private fun addRow(c: MatrixCursor, f: File) {
        val b = base
        var flags = 0
        if (f.canWrite()) {
            flags = if (f.isDirectory) Document.FLAG_DIR_SUPPORTS_CREATE else Document.FLAG_SUPPORTS_WRITE
            if (f != b) flags = flags or Document.FLAG_SUPPORTS_DELETE or Document.FLAG_SUPPORTS_RENAME
        }
        c.newRow().apply {
            add(Document.COLUMN_DOCUMENT_ID, docId(b, f))
            add(Document.COLUMN_DISPLAY_NAME, if (f == b) title(requireContext()) else f.name)
            add(Document.COLUMN_MIME_TYPE, mimeOf(f))
            add(Document.COLUMN_SIZE, if (f.isFile) f.length() else null)
            add(Document.COLUMN_LAST_MODIFIED, f.lastModified())
            add(Document.COLUMN_FLAGS, flags)
        }
    }

    protected fun notifyChildren(dir: File) {
        requireContext().contentResolver.notifyChange(DocumentsContract.buildChildDocumentsUri(authority, docId(base, dir)), null)
    }

    companion object {
        const val ROOT_ID = "app"

        val ROOT_COLUMNS = arrayOf(
            Root.COLUMN_ROOT_ID, Root.COLUMN_DOCUMENT_ID, Root.COLUMN_TITLE, Root.COLUMN_SUMMARY,
            Root.COLUMN_FLAGS, Root.COLUMN_ICON, Root.COLUMN_AVAILABLE_BYTES, Root.COLUMN_MIME_TYPES,
        )
        val DOC_COLUMNS = arrayOf(
            Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE,
            Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED, Document.COLUMN_FLAGS,
        )

        /** Id of a file: "app" and the path relative to the base folder ("app" alone is the root). */
        fun docId(base: File, f: File): String =
            if (f.path == base.path) ROOT_ID else ROOT_ID + "/" + f.path.removePrefix(base.path + File.separator).replace(File.separatorChar, '/')

        /** The file for an id, or null if the id leaves the base folder (`..`, absolute path, link). */
        fun resolve(base: File, documentId: String): File? {
            if (documentId == ROOT_ID) return base
            val rel = documentId.removePrefix("$ROOT_ID/").takeIf { documentId.startsWith("$ROOT_ID/") } ?: return null
            if (rel.isEmpty() || rel.startsWith("/") || rel.split('/').any { it == ".." || it.isEmpty() }) return null
            val f = File(base, rel).canonicalFile
            return f.takeIf { it.path == base.path || it.path.startsWith(base.path + File.separator) }
        }

        /** Accepted file name: no slash, not "." or "..", no NUL. */
        fun safeName(name: String): String? =
            name.trim().takeIf { it.isNotEmpty() && it != "." && it != ".." && '/' !in it && '\u0000' !in it }

        fun mimeOf(f: File): String {
            if (f.isDirectory) return Document.MIME_TYPE_DIR
            val ext = f.name.substringAfterLast('.', "").lowercase()
            return MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "application/octet-stream"
        }
    }
}
