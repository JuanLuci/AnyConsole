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
 * Mostra os arquivos do app no seletor e no app Arquivos do Android, como o
 * Termux faz: a pasta [baseDir] (por padrão o `files/` do app) aparece como um
 * local com o nome do app, e dá pra copiar BIOS, jogos e saves pra dentro ou
 * pra fora sem root e sem `adb`.
 *
 * Declarado no manifesto com a autoridade `<applicationId>.documents` (o
 * `libretro-host` já declara nos plugins libretro; o shell declara no dele).
 * Só o sistema chama (permissão MANAGE_DOCUMENTS), e nada sai de [baseDir].
 */
open class AppFilesProvider : DocumentsProvider() {

    /** Pasta mostrada. Subpastas listadas em [folders] são criadas na primeira consulta. */
    protected open val baseDir: File get() = requireContext().filesDir

    /** Pastas que sempre aparecem, mesmo vazias (ex.: "system" pra BIOS). */
    protected open val folders: List<String> get() = emptyList()

    /** Linha de baixo do local no app Arquivos. */
    protected open fun summary(context: Context): String? = null

    /** Nome do local no app Arquivos (por padrão o nome do app). */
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
        val name = safeName(displayName) ?: throw FileNotFoundException("nome inválido: $displayName")
        var f = File(dir, name)
        // Nome repetido: "x (1).bin", como o próprio Android faz.
        var n = 1
        while (f.exists()) {
            val stem = name.substringBeforeLast('.', name)
            val ext = name.substringAfterLast('.', "").let { if (it.isEmpty() || it == name) "" else ".$it" }
            f = File(dir, "$stem ($n)$ext")
            n++
        }
        val ok = if (mimeType == Document.MIME_TYPE_DIR) f.mkdir() else f.createNewFile()
        if (!ok) throw FileNotFoundException("não deu pra criar ${f.name}")
        notifyChildren(dir)
        return docId(base, f)
    }

    override fun deleteDocument(documentId: String) {
        val f = fileOf(documentId)
        if (f == base) throw FileNotFoundException("a raiz não sai")
        if (!f.deleteRecursively()) throw FileNotFoundException("não deu pra apagar ${f.name}")
        f.parentFile?.let { notifyChildren(it) }
    }

    override fun renameDocument(documentId: String, displayName: String): String {
        val f = fileOf(documentId)
        val name = safeName(displayName) ?: throw FileNotFoundException("nome inválido: $displayName")
        if (f == base) throw FileNotFoundException("a raiz não muda de nome")
        val to = File(f.parentFile, name)
        if (to.exists() || !f.renameTo(to)) throw FileNotFoundException("não deu pra renomear pra $name")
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
        resolve(base, documentId) ?: throw FileNotFoundException("fora da pasta do app: $documentId")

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

        /** Id de um arquivo: "app" e o caminho relativo à pasta base ("app" sozinho é a raiz). */
        fun docId(base: File, f: File): String =
            if (f.path == base.path) ROOT_ID else ROOT_ID + "/" + f.path.removePrefix(base.path + File.separator).replace(File.separatorChar, '/')

        /** O arquivo de um id, ou null se o id sair da pasta base (`..`, caminho absoluto, link). */
        fun resolve(base: File, documentId: String): File? {
            if (documentId == ROOT_ID) return base
            val rel = documentId.removePrefix("$ROOT_ID/").takeIf { documentId.startsWith("$ROOT_ID/") } ?: return null
            if (rel.isEmpty() || rel.startsWith("/") || rel.split('/').any { it == ".." || it.isEmpty() }) return null
            val f = File(base, rel).canonicalFile
            return f.takeIf { it.path == base.path || it.path.startsWith(base.path + File.separator) }
        }

        /** Nome de arquivo aceito: sem barra, sem "." nem "..", sem NUL. */
        fun safeName(name: String): String? =
            name.trim().takeIf { it.isNotEmpty() && it != "." && it != ".." && '/' !in it && '\u0000' !in it }

        fun mimeOf(f: File): String {
            if (f.isDirectory) return Document.MIME_TYPE_DIR
            val ext = f.name.substringAfterLast('.', "").lowercase()
            return MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "application/octet-stream"
        }
    }
}
