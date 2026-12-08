package com.anyconsole.shell.library

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.util.Log
import com.anyconsole.shell.CoreRegistry
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

/**
 * Backup dos saves num .zip: os save states do app (`states/`), os saves dos
 * cores baixados (`saves/`) e os de cada plugin (`plugins/<pacote>/saves/`).
 * Restaurar põe tudo de volta no lugar, por cima do que houver.
 */
object SaveBackup {

    private const val TAG = "SaveBackup"

    /** Nome do arquivo do backup automático na pasta escolhida. */
    const val AUTO_NAME = "AnyConsole-saves.zip"

    /** Escreve o backup em [out]. Devolve quantos arquivos foram. Bloqueia. */
    fun write(context: Context, out: OutputStream): Int {
        var count = 0
        ZipOutputStream(out).use { zip ->
            fun put(name: String, bytes: ByteArray) {
                zip.putNextEntry(ZipEntry(name))
                zip.write(bytes)
                zip.closeEntry()
                count++
            }
            for (top in listOf("states", "saves")) {
                val dir = File(context.filesDir, top)
                dir.walkTopDown().filter { it.isFile }.forEach { f ->
                    runCatching { put("$top/" + f.relativeTo(dir).invariantSeparatorsPath, f.readBytes()) }
                        .onFailure { Log.w(TAG, "Fora do backup: $f", it) }
                }
            }
            for (pkg in plugins(context)) {
                for (e in PluginFiles.list(context, pkg, "saves")) {
                    val bytes = PluginFiles.read(context, pkg, e.path) ?: continue
                    put("plugins/$pkg/${e.path}", bytes)
                }
            }
        }
        return count
    }

    /** Põe de volta um backup lido de [input]. Devolve quantos arquivos voltaram. Bloqueia. */
    fun restore(context: Context, input: InputStream): Int {
        val base = context.filesDir.canonicalFile
        val installed = plugins(context).toSet()
        var count = 0
        ZipInputStream(input).use { zip ->
            while (true) {
                val e = zip.nextEntry ?: break
                if (e.isDirectory) continue
                val name = e.name.replace('\\', '/')
                val parts = name.split('/')
                if (parts.any { it == ".." || it.isEmpty() }) continue
                val bytes = zip.readBytes()
                val ok = runCatching {
                    when {
                        parts[0] == "states" || parts[0] == "saves" -> {
                            val f = File(base, name).canonicalFile
                            // Nada fora da pasta do app.
                            if (!f.path.startsWith(base.path + File.separator)) return@runCatching false
                            f.parentFile?.mkdirs()
                            f.writeBytes(bytes)
                            true
                        }
                        parts[0] == "plugins" && parts.size >= 4 && parts[2] == "saves" && parts[1] in installed -> {
                            PluginFiles.write(context, parts[1], parts.drop(2).joinToString("/"), bytes)
                            true
                        }
                        else -> false
                    }
                }.onFailure { Log.w(TAG, "Não voltou: $name", it) }.getOrDefault(false)
                if (ok) count++
            }
        }
        return count
    }

    /** Grava (ou troca) [AUTO_NAME] na pasta [tree] escolhida pelo usuário. false se não deu. */
    fun toFolder(context: Context, tree: Uri): Boolean = runCatching {
        val resolver = context.contentResolver
        val dirId = DocumentsContract.getTreeDocumentId(tree)
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, dirId)
        val existing = resolver.query(
            children,
            arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_DISPLAY_NAME),
            null, null, null,
        )?.use { c ->
            var id: String? = null
            while (c.moveToNext()) if (c.getString(1) == AUTO_NAME) id = c.getString(0)
            id
        }
        val doc = existing?.let { DocumentsContract.buildDocumentUriUsingTree(tree, it) }
            ?: DocumentsContract.createDocument(
                resolver,
                DocumentsContract.buildDocumentUriUsingTree(tree, dirId),
                "application/zip",
                AUTO_NAME,
            )
            ?: return@runCatching false
        resolver.openOutputStream(doc, "wt")?.use { write(context, it) } != null
    }.onFailure { Log.w(TAG, "Backup automático falhou", it) }.getOrDefault(false)

    /**
     * Os plugins de core instalados (os cores baixados ficam em `saves/` do
     * app). Apps externos não: os saves deles são deles.
     */
    private fun plugins(context: Context): List<String> =
        CoreRegistry.query(context)
            .filter { it.runtimeId == null && !it.external && it.packageName != context.packageName }
            .map { it.packageName }
            .distinct()
}
