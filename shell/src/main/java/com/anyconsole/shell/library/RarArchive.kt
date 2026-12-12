package com.anyconsole.shell.library

import com.github.junrar.Archive
import com.github.junrar.ArchiveOptions
import com.github.junrar.exception.InitDeciphererFailedException
import com.github.junrar.exception.MissingNextVolumeException
import com.github.junrar.exception.MissingPreviousVolumeException
import com.github.junrar.exception.RarException
import com.github.junrar.exception.UnsupportedDictionarySizeException
import com.github.junrar.exception.UnsupportedRarEncryptedException
import com.github.junrar.exception.UnsupportedRarMethodException
import com.github.junrar.exception.UnsupportedRarVersionException
import com.github.junrar.exception.WrongPasswordException
import com.github.junrar.io.SeekableReadOnlyByteChannel
import com.github.junrar.rarfile.FileHeader
import com.github.junrar.rarfile.HostSystem
import com.github.junrar.rarfile.rar5.Rar5RedirType
import com.github.junrar.volume.Volume
import com.github.junrar.volume.VolumeManager
import java.io.EOFException
import java.io.IOException
import java.io.OutputStream
import java.nio.Buffer
import java.nio.ByteBuffer
import java.nio.channels.SeekableByteChannel

/**
 * .rar (RAR4 and RAR5) through junrar, which is plain Java under the UnRAR license
 * (see LICENSE.md: allowed in `shell` only). As that license asks: this code may not
 * be used to develop a RAR (WinRAR) compatible archiver.
 *
 * Before junrar sees the archive, its first header says whether the file list is
 * encrypted or the archive is one part of several; after junrar reads the file list,
 * each entry says whether it is encrypted, a link, or needs a dictionary bigger than
 * the memory the app can spare. All of those are refused with an [Archives.Reason]
 * before anything is extracted.
 *
 * Extraction runs on the caller's thread and pushes the content into the caller's
 * stream ([Archive.extractFile]); [Archive.getInputStream] would start a thread.
 */
internal object RarArchive {

    /** [memory]: the most a dictionary may take, in bytes (see [heapBudget]). */
    fun open(channel: SeekableByteChannel, memory: Long = heapBudget()): Archives.Reader {
        val head = ByteArray(HEAD_BYTES)
        channel.position(0)
        val got = readFully(channel, head)
        val info = RarHeader.parse(head.copyOf(got)) ?: throw Archives.Unreadable(Archives.Reason.DAMAGED)
        RarHeader.refusal(info)?.let { throw Archives.Unreadable(it) }

        val options = ArchiveOptions.builder().maxDictionarySize(memory.coerceAtLeast(1)).build()
        val archive = junrar {
            channel.position(0)
            Archive(OneVolume(channel), options)
        }
        try {
            if (archive.hasBrokenHeaders()) throw Archives.Unreadable(Archives.Reason.DAMAGED)
            return JunrarReader(archive, junrar { archive.fileHeaders }, memory)
        } catch (e: Throwable) {
            runCatching { archive.close() }
            throw e
        }
    }

    /**
     * Half of the heap still free: what a dictionary may take while the importer's own
     * buffers and the rest of the app keep running.
     */
    fun heapBudget(): Long {
        val rt = Runtime.getRuntime()
        val used = rt.totalMemory() - rt.freeMemory()
        return ((rt.maxMemory() - used) / 2).coerceAtLeast(1)
    }

    /** Enough for the signature and the first header of both versions. */
    private const val HEAD_BYTES = 64

    private fun readFully(channel: SeekableByteChannel, into: ByteArray): Int {
        val buf = ByteBuffer.wrap(into)
        while (buf.hasRemaining() && channel.read(buf) >= 0) Unit
        return buf.position()
    }

    /** Runs a junrar call, turning its failures into what the importer understands. */
    private inline fun <T> junrar(call: () -> T): T = try {
        call()
    } catch (e: RarException) {
        throw RarFailure.of(e)
    } catch (e: OutOfMemoryError) {
        throw Archives.Unreadable(Archives.Reason.MEMORY, e)
    }
}

/** What each junrar failure means to the user. */
internal object RarFailure {

    fun reasonFor(e: RarException): Archives.Reason = when (e) {
        is UnsupportedRarEncryptedException, is WrongPasswordException, is InitDeciphererFailedException ->
            Archives.Reason.ENCRYPTED
        is MissingNextVolumeException, is MissingPreviousVolumeException -> Archives.Reason.MULTI_VOLUME
        is UnsupportedDictionarySizeException -> Archives.Reason.MEMORY
        is UnsupportedRarMethodException, is UnsupportedRarVersionException -> Archives.Reason.UNSUPPORTED
        else -> Archives.Reason.DAMAGED
    }

    /**
     * junrar wraps everything it catches in a [RarException]. A read error of the file
     * itself is passed on as it is (the importer reports it like any other); the end of
     * the file arriving too soon means the archive is cut short.
     */
    fun of(e: RarException): IOException {
        val io = generateSequence(e.cause) { it.cause }.firstOrNull { it is IOException }
        if (io != null && io !is EOFException) return io as IOException
        return Archives.Unreadable(reasonFor(e), e)
    }
}

/**
 * The entries of an open junrar [Archive]. Folders and links are left out; the rest
 * must be readable as they are, or the whole archive is refused here, before the
 * importer starts writing.
 */
internal class JunrarReader(
    private val archive: Archive,
    headers: List<FileHeader>,
    memory: Long,
) : Archives.Reader {

    private val files = headers.filter { !it.isDirectory && !isLink(it) }

    init {
        // Solid archives decompress skipped entries too, so every entry counts.
        if (headers.any { dictionaryOf(it) > memory }) throw Archives.Unreadable(Archives.Reason.MEMORY)
        if (files.any { it.isEncrypted }) throw Archives.Unreadable(Archives.Reason.ENCRYPTED)
    }

    override val items = files.map { Archives.Item(Archives.clean(it.fileName), if (it.isUnpSizeUnknown) -1 else it.fullUnpackSize) }

    override fun read(visit: (Archives.Item, Archives.Content) -> Unit) {
        for ((header, item) in files.zip(items)) {
            visit(item) { out -> extract(header, out) }
        }
    }

    private fun extract(header: FileHeader, out: OutputStream) {
        val watched = Watched(out)
        try {
            archive.extractFile(header, watched)
        } catch (e: RarException) {
            // A failure of the destination (full disk, cancelled import) is not the archive's.
            watched.failure?.let { throw it }
            throw RarFailure.of(e)
        } catch (e: OutOfMemoryError) {
            throw Archives.Unreadable(Archives.Reason.MEMORY, e)
        }
    }

    override fun close() = archive.close()

    companion object {
        /** RAR 1.5 to 4.x decode with a fixed 4 MiB window. */
        private const val RAR4_WINDOW = 4L shl 20

        private const val S_IFMT = 0xF000
        private const val S_IFLNK = 0xA000

        fun dictionaryOf(h: FileHeader): Long = if (h.isRar5Container) h.rar5WinSize else RAR4_WINDOW

        /** Symbolic and hard links, and RAR5's file copies: nothing of their own to extract. */
        fun isLink(h: FileHeader): Boolean {
            val redirection = h.redirection?.type
            if (redirection != null && redirection != Rar5RedirType.NONE) return true
            return h.hostOS == HostSystem.unix && h.fileAttr and S_IFMT == S_IFLNK
        }
    }

    /** Remembers what the destination itself threw, which junrar would wrap. */
    private class Watched(private val out: OutputStream) : OutputStream() {
        var failure: Throwable? = null

        override fun write(b: Int) = guard { out.write(b) }

        override fun write(b: ByteArray, off: Int, len: Int) = guard { out.write(b, off, len) }

        override fun flush() = guard { out.flush() }

        private inline fun guard(block: () -> Unit) {
            try {
                block()
            } catch (t: Throwable) {
                failure = t
                throw t
            }
        }
    }
}

/** The one volume junrar gets: the channel the importer opened. */
private class OneVolume(private val file: SeekableByteChannel) : VolumeManager {
    override fun nextVolume(archive: Archive, lastVolume: Volume?): Volume? =
        if (lastVolume != null) {
            null
        } else {
            object : Volume {
                override fun getChannel(): SeekableReadOnlyByteChannel = ChannelReader(file)
                override fun getLength() = file.size()
                override fun getArchive() = archive
            }
        }
}

/**
 * junrar's view of a [SeekableByteChannel], with a small read buffer: junrar reads
 * headers a few bytes at a time. Closing it leaves the channel to its owner.
 */
internal class ChannelReader(private val channel: SeekableByteChannel) : SeekableReadOnlyByteChannel {
    private val buf = ByteBuffer.allocate(64 * 1024).also { (it as Buffer).limit(0) }

    /** Where [buf]'s first byte is in the file. */
    private var start = 0L

    override fun getPosition() = start + buf.position()

    override fun setPosition(pos: Long) {
        if (pos >= start && pos <= start + buf.limit()) {
            (buf as Buffer).position((pos - start).toInt())
        } else {
            start = pos
            (buf as Buffer).limit(0)
        }
    }

    private fun fill(): Boolean {
        start += buf.position()
        (buf as Buffer).clear()
        channel.position(start)
        val n = channel.read(buf)
        (buf as Buffer).flip()
        return n > 0
    }

    override fun read(): Int {
        if (!buf.hasRemaining() && !fill()) return -1
        return buf.get().toInt() and 0xFF
    }

    override fun read(buffer: ByteArray, off: Int, count: Int): Int {
        if (count == 0) return 0
        if (!buf.hasRemaining() && !fill()) return -1
        val n = minOf(count, buf.remaining())
        buf.get(buffer, off, n)
        return n
    }

    override fun readFully(buffer: ByteArray, count: Int): Int {
        var done = 0
        while (done < count) {
            val n = read(buffer, done, count - done)
            if (n < 0) throw EOFException()
            done += n
        }
        return count
    }

    override fun close() = Unit
}

/**
 * The first header of a .rar, read by hand from the format's public description
 * (RARLAB's "RAR 5.0 archive format" and the RAR 4 technote). Only what must be
 * refused before junrar reads further: a file list that is encrypted, or an archive
 * that is one part of several.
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
