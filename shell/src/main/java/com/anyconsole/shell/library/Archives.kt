package com.anyconsole.shell.library

import org.apache.commons.compress.archivers.sevenz.SevenZFile
import org.apache.commons.compress.archivers.zip.ZipFile
import java.io.Closeable
import java.io.IOException
import java.io.OutputStream
import java.nio.channels.SeekableByteChannel

/**
 * Compressed archives (.zip, .7z, .rar) the user adds: lists what's inside
 * and hands over each file in sequence, without extracting everything to disk.
 *
 * A solid .7z can only be read in order, so reading is a single pass: [read]
 * shows each item and the caller decides whether to consume the content or skip.
 *
 * Doesn't use Android: can be tested on the PC.
 */
object Archives {

    val EXTENSIONS = setOf("zip", "7z", "rar")

    fun isArchive(name: String) = CoreMatch.extensionOf(name) in EXTENSIONS

    /** A file inside the archive. [path] with "/" between folders. */
    data class Item(val path: String, val size: Long) {
        val name: String get() = path.substringAfterLast('/')
    }

    interface Reader : Closeable {
        /** The files (without the folders), in the order they are stored. */
        val items: List<Item>

        /**
         * Goes through the items in order; [visit] can write the content out (only
         * during the call) or ignore it.
         */
        fun read(visit: (Item, Content) -> Unit)
    }

    /**
     * An item's content. Written out rather than read, because the .rar reader can
     * only push what it decompresses into a stream.
     */
    fun interface Content {
        fun writeTo(out: OutputStream)
    }

    /** Why an archive can't be read, in terms the user can act on. */
    enum class Reason { ENCRYPTED, MULTI_VOLUME, UNSUPPORTED, DAMAGED, MEMORY }

    /** The archive itself can't be read (not the disk or the destination). */
    class Unreadable(val reason: Reason, cause: Throwable? = null) : IOException("archive: $reason", cause)

    /** Opens [channel] as .zip, .7z or .rar, by the extension of [name]. */
    fun open(name: String, channel: SeekableByteChannel): Reader = when (CoreMatch.extensionOf(name)) {
        "zip" -> ZipReader(ZipFile.builder().setSeekableByteChannel(channel).get())
        "7z" -> SevenZReader(SevenZFile.builder().setSeekableByteChannel(channel).get())
        "rar" -> RarArchive.open(channel)
        else -> throw IllegalArgumentException("not .zip, .7z or .rar: $name")
    }

    private class ZipReader(private val zip: ZipFile) : Reader {
        private val entries = zip.entriesInPhysicalOrder.toList().filter { !it.isDirectory }

        override val items = entries.map { Item(clean(it.name), it.size) }

        override fun read(visit: (Item, Content) -> Unit) {
            for ((entry, item) in entries.zip(items)) {
                visit(item) { out -> zip.getInputStream(entry).use { it.copyTo(out, BUFFER) } }
            }
        }

        override fun close() = zip.close()
    }

    private class SevenZReader(private val file: SevenZFile) : Reader {
        override val items = file.entries.filter { !it.isDirectory && !it.isAntiItem }.map { Item(clean(it.name), it.size) }

        override fun read(visit: (Item, Content) -> Unit) {
            while (true) {
                val entry = file.nextEntry ?: break
                if (entry.isDirectory || entry.isAntiItem) continue
                visit(Item(clean(entry.name), entry.size)) { out -> file.getInputStream(entry).copyTo(out, BUFFER) }
            }
        }

        override fun close() = file.close()
    }

    private const val BUFFER = 1 shl 20

    /** Windows backslashes become "/", with no leading "/". */
    internal fun clean(path: String) = path.replace('\\', '/').trimStart('/')
}
