package com.anyconsole.shell.library

import org.apache.commons.compress.archivers.sevenz.SevenZFile
import org.apache.commons.compress.archivers.zip.ZipFile
import java.io.Closeable
import java.io.InputStream
import java.nio.channels.SeekableByteChannel

/**
 * Arquivos compactados (.zip, .7z) que o usuário adiciona: lista o que tem
 * dentro e entrega cada arquivo em sequência, sem extrair tudo pro disco.
 *
 * O .7z sólido só se lê em ordem, então a leitura é uma passada só: [read]
 * mostra cada item e quem chama decide se consome o conteúdo ou pula.
 *
 * Não usa Android: dá pra testar no PC.
 */
object Archives {

    val EXTENSIONS = setOf("zip", "7z")

    fun isArchive(name: String) = CoreMatch.extensionOf(name) in EXTENSIONS

    /** Um arquivo dentro do compactado. [path] com "/" entre as pastas. */
    data class Item(val path: String, val size: Long) {
        val name: String get() = path.substringAfterLast('/')
    }

    interface Reader : Closeable {
        /** Os arquivos (sem as pastas), na ordem em que estão gravados. */
        val items: List<Item>

        /**
         * Passa pelos itens em ordem; [visit] pode ler o stream (só durante
         * a chamada) ou ignorá-lo.
         */
        fun read(visit: (Item, InputStream) -> Unit)
    }

    /** Abre [channel] como .zip ou .7z, pela extensão de [name]. */
    fun open(name: String, channel: SeekableByteChannel): Reader = when (CoreMatch.extensionOf(name)) {
        "zip" -> ZipReader(ZipFile.builder().setSeekableByteChannel(channel).get())
        "7z" -> SevenZReader(SevenZFile.builder().setSeekableByteChannel(channel).get())
        else -> throw IllegalArgumentException("não é .zip nem .7z: $name")
    }

    private class ZipReader(private val zip: ZipFile) : Reader {
        private val entries = zip.entriesInPhysicalOrder.toList().filter { !it.isDirectory }

        override val items = entries.map { Item(clean(it.name), it.size) }

        override fun read(visit: (Item, InputStream) -> Unit) {
            for ((entry, item) in entries.zip(items)) {
                zip.getInputStream(entry).use { visit(item, it) }
            }
        }

        override fun close() = zip.close()
    }

    private class SevenZReader(private val file: SevenZFile) : Reader {
        override val items = file.entries.filter { !it.isDirectory && !it.isAntiItem }.map { Item(clean(it.name), it.size) }

        override fun read(visit: (Item, InputStream) -> Unit) {
            while (true) {
                val entry = file.nextEntry ?: break
                if (entry.isDirectory || entry.isAntiItem) continue
                visit(Item(clean(entry.name), entry.size), file.getInputStream(entry))
            }
        }

        override fun close() = file.close()
    }

    /** Barras do Windows viram "/", sem "/" no começo. */
    private fun clean(path: String) = path.replace('\\', '/').trimStart('/')
}
