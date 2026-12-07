package com.anyconsole.shell.library

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract

/**
 * Jogos de uma pasta inteira e das subpastas. A parte que decide (o que é
 * jogo, o que vai junto) não usa Android: dá pra testar no PC. Quem lista as
 * pastas de verdade é [DocumentTree].
 *
 * Igual à varredura do shell do Windows (`library::games_in`): até
 * [MAX_DEPTH] níveis, pastas ocultas puladas, as folhas (.cue, .m3u...) levam
 * os arquivos que citam como extras ([GameFiles.group], por pasta), e ficam
 * de fora executáveis de DOS/PSP/PS3 e .bin sem console no conteúdo.
 */
object FolderScan {

    const val MAX_DEPTH = 8
    const val MAX_ENTRIES = 50_000

    /**
     * Programas de DOS (uma pasta de jogo de DOS tem vários .exe, e o jogo é
     * um deles) e executáveis internos de PSP/PS3: entram um por um, pelo
     * seletor de arquivo.
     */
    val NOT_FROM_FOLDERS = setOf("exe", "com", "bat", "conf", "elf", "prx", "self")

    /** [size]: em bytes, -1 se não se sabe. */
    data class Entry<T>(val ref: T, val name: String, val isDir: Boolean, val size: Long = -1)

    /** Os arquivos de cada pasta, a começar por [root]. */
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
     * Os jogos dos arquivos de uma pasta. [opens]: algum core instalado abre
     * esse nome de arquivo; [knownConsole]: o conteúdo diz o console (só
     * consultado pra .bin); [read]: o texto de uma folha.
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

/** Uma pasta escolhida com ACTION_OPEN_DOCUMENT_TREE, pelo DocumentsContract. */
object DocumentTree {

    /** O documento da pasta escolhida. */
    fun root(tree: Uri): Uri = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))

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
