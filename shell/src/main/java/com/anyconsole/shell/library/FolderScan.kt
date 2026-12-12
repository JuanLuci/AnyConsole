package com.anyconsole.shell.library

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract

/**
 * Games from a whole folder and its subfolders. The deciding part (what is a
 * game, what goes along with it) doesn't use Android: can be tested on the PC.
 * [DocumentTree] is what actually lists the folders.
 *
 * Same as the Windows shell's scan (`library::games_in`): up to
 * [MAX_DEPTH] levels, hidden folders skipped, sheets (.cue, .m3u...) take
 * the files they list as extras ([GameFiles.group], per folder), and
 * DOS/PSP/PS3 executables and .bin files with no console in the content are left out.
 */
object FolderScan {

    const val MAX_DEPTH = 8
    const val MAX_ENTRIES = 50_000

    /**
     * DOS programs (a DOS game folder has several .exe files, and the game is
     * one of them) and internal PSP/PS3 executables: added one by one, through
     * the file picker.
     */
    val NOT_FROM_FOLDERS = setOf("exe", "com", "bat", "conf", "elf", "prx", "self")

    /** [size]: in bytes, -1 if unknown. */
    data class Entry<T>(val ref: T, val name: String, val isDir: Boolean, val size: Long = -1)

    /** The files of each folder, starting with [root]. */
    fun <T> folders(root: T, list: (T) -> List<Entry<T>>): List<List<Entry<T>>> {
        val out = ArrayList<List<Entry<T>>>()
        var budget = MAX_ENTRIES
        fun visit(dir: T, depth: Int) {
            val files = ArrayList<Entry<T>>()
            val subdirs = ArrayList<Entry<T>>()
            for (e in list(dir).sortedBy { it.name.lowercase() }) {
                if (budget-- <= 0) break
                if (e.name.startsWith(".")) continue
                if (e.isDir) subdirs += e else files += e
            }
            if (files.isNotEmpty()) out += files
            if (depth < MAX_DEPTH) for (d in subdirs) if (budget > 0) visit(d.ref, depth + 1)
        }
        visit(root, 0)
        return out
    }

    /**
     * The games among a folder's files. [opens]: some installed core opens
     * that file name; [knownConsole]: the content tells the console (only
     * checked for .bin); [read]: the text of a sheet.
     */
    fun <T> games(
        files: List<Entry<T>>,
        opens: (String) -> Boolean,
        knownConsole: (Entry<T>) -> Boolean,
        read: (T) -> String?,
    ): List<GameFiles.Group<Entry<T>>> =
        GameFiles.group(files, { it.name }, { read(it.ref) }).filter { g ->
            val ext = CoreMatch.extensionOf(g.main.name)
            ext !in NOT_FROM_FOLDERS && opens(g.main.name) && (ext != "bin" || knownConsole(g.main))
        }
}

/** A folder picked with ACTION_OPEN_DOCUMENT_TREE, through DocumentsContract. */
object DocumentTree {

    /** The picked folder's document. */
    fun root(tree: Uri): Uri = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))

    /** The folder's name; null if it is gone or can no longer be read. */
    fun name(resolver: ContentResolver, tree: Uri): String? = runCatching {
        resolver.query(root(tree), arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) ?: "" else null
        }
    }.getOrNull()

    fun list(resolver: ContentResolver, tree: Uri, dir: Uri): List<FolderScan.Entry<Uri>> {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, DocumentsContract.getDocumentId(dir))
        val cols = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
            DocumentsContract.Document.COLUMN_SIZE,
        )
        val out = ArrayList<FolderScan.Entry<Uri>>()
        runCatching {
            resolver.query(children, cols, null, null, null)?.use { c ->
                while (c.moveToNext()) {
                    val id = c.getString(0) ?: continue
                    val name = c.getString(1) ?: continue
                    val isDir = c.getString(2) == DocumentsContract.Document.MIME_TYPE_DIR
                    val size = if (c.isNull(3)) -1L else c.getLong(3)
                    out += FolderScan.Entry(DocumentsContract.buildDocumentUriUsingTree(tree, id), name, isDir, size)
                }
            }
        }
        return out
    }
}
