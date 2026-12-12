package com.anyconsole.shell.library

import me.zhanghai.android.libarchive.Archive
import me.zhanghai.android.libarchive.ArchiveEntry
import me.zhanghai.android.libarchive.ArchiveException
import java.io.Closeable
import java.io.IOException
import java.io.InputStream
import java.nio.Buffer
import java.nio.ByteBuffer
import java.nio.channels.SeekableByteChannel

/**
 * .rar (RAR4 and RAR5) through libarchive (BSD), via libarchive-android (Apache 2.0).
 *
 * libarchive only reads forward, so [Archives.Reader.items] costs one pass over the
 * headers and [Archives.Reader.read] opens the archive again. What libarchive can't
 * do (encrypted headers, split archives) is caught from the archive's own first header
 * before any native code runs, so the user gets a message instead of a vague error.
 */
internal object RarArchive {

    fun open(channel: SeekableByteChannel): Archives.Reader {
        val head = ByteArray(HEAD_BYTES)
        channel.position(0)
        val got = readFully(channel, head)
        val info = RarHeader.parse(head.copyOf(got)) ?: throw Archives.Unreadable(Archives.Reason.DAMAGED)
        RarHeader.refusal(info)?.let { throw Archives.Unreadable(it) }
        return EntryReader { LibArchiveEntries(channel, info) }
    }

    /** Enough for the signature and the first header of both versions. */
    private const val HEAD_BYTES = 64

    private fun readFully(channel: SeekableByteChannel, into: ByteArray): Int {
        val buf = ByteBuffer.wrap(into)
        while (buf.hasRemaining() && channel.read(buf) >= 0) Unit
        return buf.position()
    }
}

/**
 * The first header of a .rar, read by hand from the format's public description
 * (RARLAB's "RAR 5.0 archive format" and the RAR 4 technote). Only the flags the
 * importer needs: whether it is a part of a split archive, solid, or has its file
 * list encrypted.
 */
internal object RarHeader {

    data class Info(val version: Int, val volume: Boolean, val solid: Boolean, val encryptedHeaders: Boolean)

    private val SIGNATURE_4 = byteArrayOf(0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x00)
    private val SIGNATURE_5 = byteArrayOf(0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x01, 0x00)

    /** Null: [head] doesn't start like a RAR archive. */
    fun parse(head: ByteArray): Info? = when {
        head.startsWith(SIGNATURE_5) -> parse5(head, SIGNATURE_5.size)
        head.startsWith(SIGNATURE_4) -> parse4(head, SIGNATURE_4.size)
        else -> null
    }

    /** What makes the archive unreadable before even trying, or null. */
    fun refusal(info: Info): Archives.Reason? = when {
        info.encryptedHeaders -> Archives.Reason.ENCRYPTED
        info.volume -> Archives.Reason.MULTI_VOLUME
        else -> null
    }

    /**
     * Turns a libarchive error into a reason. Its messages aren't an API, so the
     * header comes first; the words are only a fallback.
     */
    fun reasonFor(info: Info, message: String?): Archives.Reason {
        val m = message.orEmpty().lowercase()
        return when {
            "encrypt" in m || "passphrase" in m || "password" in m -> Archives.Reason.ENCRYPTED
            "volume" in m -> Archives.Reason.MULTI_VOLUME
            // libarchive reads solid RAR5, but not solid RAR4.
            info.version == 4 && info.solid -> Archives.Reason.UNSUPPORTED
            "unsupported" in m || "not supported" in m || "unavailable" in m -> Archives.Reason.UNSUPPORTED
            else -> Archives.Reason.DAMAGED
        }
    }

    // RAR 1.5 to 4.x: HEAD_CRC(2) HEAD_TYPE(1) HEAD_FLAGS(2) HEAD_SIZE(2), main header type 0x73.
    private fun parse4(b: ByteArray, at: Int): Info? {
        if (b.size < at + 7 || (b[at + 2].toInt() and 0xFF) != 0x73) return null
        val flags = (b[at + 3].toInt() and 0xFF) or ((b[at + 4].toInt() and 0xFF) shl 8)
        return Info(
            version = 4,
            volume = flags and 0x0001 != 0,
            solid = flags and 0x0008 != 0,
            encryptedHeaders = flags and 0x0080 != 0,
        )
    }

    // RAR 5: CRC32(4), then header size, type and flags as vints; the extra area and
    // data sizes follow if the flags say so, then the header's own fields.
    private fun parse5(b: ByteArray, start: Int): Info? {
        val r = VintReader(b, start + 4)
        r.next() ?: return null // header size
        val type = r.next() ?: return null
        val flags = r.next() ?: return null
        return when (type) {
            // Archive encryption header: everything after it, the file list included, is encrypted.
            4L -> Info(version = 5, volume = false, solid = false, encryptedHeaders = true)
            1L -> {
                if (flags and 0x0001L != 0L) r.next() ?: return null // extra area size
                if (flags and 0x0002L != 0L) r.next() ?: return null // data size
                val archive = r.next() ?: return null
                Info(version = 5, volume = archive and 0x0001L != 0L, solid = archive and 0x0004L != 0L, encryptedHeaders = false)
            }
            else -> null
        }
    }

    /** RAR5 variable-length integers: 7 bits per byte, low bits first, high bit = more. */
    private class VintReader(private val b: ByteArray, private var at: Int) {
        fun next(): Long? {
            var value = 0L
            var shift = 0
            while (at < b.size && shift < 64) {
                val x = b[at++].toInt() and 0xFF
                value = value or ((x and 0x7F).toLong() shl shift)
                if (x and 0x80 == 0) return value
                shift += 7
            }
            return null
        }
    }

    private fun ByteArray.startsWith(prefix: ByteArray) =
        size >= prefix.size && prefix.indices.all { this[it] == prefix[it] }
}

/** One forward pass over an archive's entries. */
internal interface Entries : Closeable {
    data class Entry(val path: String, val size: Long, val isFile: Boolean, val encrypted: Boolean)

    /** The next entry, or null at the end. */
    fun next(): Entry?

    /** The content of the entry [next] returned last, readable until the next call. */
    fun data(): InputStream
}

/**
 * [Archives.Reader] over a format that can only be read forward: [items] is one
 * pass, [read] another, each with its own [Entries] from [open].
 */
internal class EntryReader(private val open: () -> Entries) : Archives.Reader {

    override val items: List<Archives.Item> = open().use { e ->
        val list = ArrayList<Archives.Item>()
        while (true) {
            val entry = e.next() ?: break
            if (!entry.isFile) continue
            if (entry.encrypted) throw Archives.Unreadable(Archives.Reason.ENCRYPTED)
            list += entry.toItem()
        }
        list
    }

    override fun read(visit: (Archives.Item, InputStream) -> Unit) {
        open().use { e ->
            while (true) {
                val entry = e.next() ?: break
                if (!entry.isFile) continue
                visit(entry.toItem(), e.data())
            }
        }
    }

    override fun close() = Unit

    private fun Entries.Entry.toItem() = Archives.Item(Archives.clean(path), size)
}

/** [Entries] from libarchive, reading [channel] from the start. Only RAR formats are enabled. */
private class LibArchiveEntries(private val channel: SeekableByteChannel, private val info: RarHeader.Info) : Entries {

    private val readBuffer = ByteBuffer.allocateDirect(BUFFER)
    private val dataBuffer = ByteBuffer.allocateDirect(BUFFER)
    private val archive: Long

    init {
        channel.position(0)
        archive = Archive.readNew()
        try {
            guard {
                Archive.readSupportFormatRar(archive)
                Archive.readSupportFormatRar5(archive)
                Archive.readSetCallbackData(archive, channel)
                Archive.readSetReadCallback<SeekableByteChannel>(archive) { _, _ ->
                    (readBuffer as Buffer).clear()
                    val n = try {
                        channel.read(readBuffer)
                    } catch (e: IOException) {
                        throw ArchiveException(Archive.ERRNO_FATAL, "read", e)
                    }
                    if (n < 0) {
                        null
                    } else {
                        (readBuffer as Buffer).flip()
                        readBuffer
                    }
                }
                Archive.readSetSkipCallback<SeekableByteChannel>(archive) { _, _, request ->
                    try {
                        val from = channel.position()
                        val to = minOf(channel.size(), from + request)
                        channel.position(to)
                        to - from
                    } catch (e: IOException) {
                        throw ArchiveException(Archive.ERRNO_FATAL, "skip", e)
                    }
                }
                Archive.readSetSeekCallback<SeekableByteChannel>(archive) { _, _, offset, whence ->
                    try {
                        val base = when (whence) {
                            SEEK_CUR -> channel.position()
                            SEEK_END -> channel.size()
                            else -> 0L
                        }
                        channel.position(base + offset)
                        channel.position()
                    } catch (e: IOException) {
                        throw ArchiveException(Archive.ERRNO_FATAL, "seek", e)
                    }
                }
                Archive.readOpen1(archive)
            }
        } catch (e: Throwable) {
            runCatching { Archive.readFree(archive) }
            throw e
        }
    }

    override fun next(): Entries.Entry? = guard {
        val entry = Archive.readNextHeader(archive)
        if (entry == 0L) return@guard null
        val path = ArchiveEntry.pathnameUtf8(entry) ?: ArchiveEntry.pathname(entry)?.let { String(it, Charsets.UTF_8) } ?: ""
        Entries.Entry(
            path = path,
            size = if (ArchiveEntry.sizeIsSet(entry)) ArchiveEntry.size(entry) else -1,
            isFile = ArchiveEntry.filetype(entry) == ArchiveEntry.AE_IFREG,
            encrypted = ArchiveEntry.isEncrypted(entry),
        )
    }

    override fun data(): InputStream = object : InputStream() {
        override fun read(): Int {
            val one = ByteArray(1)
            return if (read(one, 0, 1) < 0) -1 else one[0].toInt() and 0xFF
        }

        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (len == 0) return 0
            // Buffer's own methods: ByteBuffer's overrides don't exist on older Android.
            val buf: Buffer = dataBuffer
            buf.clear()
            buf.limit(minOf(len, buf.capacity()))
            guard { Archive.readData(archive, dataBuffer) }
            val n = buf.position()
            if (n == 0) return -1
            buf.flip()
            dataBuffer.get(b, off, n)
            return n
        }
    }

    // Everything that was needed is already read; an error while freeing changes nothing.
    override fun close() {
        runCatching { Archive.readFree(archive) }
    }

    /** libarchive's errors become [Archives.Unreadable]; the channel's own stay as they are. */
    private inline fun <T> guard(block: () -> T): T = try {
        block()
    } catch (e: ArchiveException) {
        if (e.cause is IOException) throw e.cause as IOException
        throw Archives.Unreadable(RarHeader.reasonFor(info, e.message), e)
    }

    private companion object {
        const val BUFFER = 256 * 1024
        const val SEEK_CUR = 1
        const val SEEK_END = 2
    }
}
