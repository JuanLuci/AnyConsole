package com.anyconsole.shell.library

import com.github.junrar.exception.CorruptHeaderException
import com.github.junrar.exception.CrcErrorException
import com.github.junrar.exception.MissingNextVolumeException
import com.github.junrar.exception.RarException
import com.github.junrar.exception.UnsupportedDictionarySizeException
import com.github.junrar.exception.UnsupportedRarEncryptedException
import com.github.junrar.exception.UnsupportedRarMethodException
import com.github.junrar.exception.WrongPasswordException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.EOFException
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.io.RandomAccessFile

/**
 * junrar is plain Java, so these tests open real .rar files (in `resources/rar`).
 * They were built by hand from RARLAB's format descriptions with the files stored
 * uncompressed, and hold only the text below: no RAR tool was available to make
 * compressed ones (see the pull request).
 */
class RarArchiveTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val cue = "FILE \"Jogo (USA).bin\" BINARY\r\n  TRACK 01 MODE1/2352\r\n    INDEX 01 00:00:00\r\n".toByteArray()
    private val track = "AnyConsole test track. Not a real game. ".repeat(64).toByteArray().copyOf(2352)
    private val readme = "Arquivo de teste do AnyConsole: so texto.\n".toByteArray()

    private val game = linkedMapOf(
        "Jogo/Jogo (USA).cue" to cue,
        "Jogo/Jogo (USA).bin" to track,
        "leia-me.txt" to readme,
    )

    // ---- Extension ----

    @Test
    fun rarIsAnArchive() {
        assertTrue(Archives.isArchive("Jogo (USA).rar"))
        assertTrue(Archives.isArchive("JOGO.RAR"))
        assertTrue("rar" in Archives.EXTENSIONS)
    }

    // ---- First header ----

    private fun bytes(vararg b: Int) = ByteArray(b.size) { b[it].toByte() }

    private val sig5 = bytes(0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x01, 0x00)
    private val sig4 = bytes(0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x00)
    private val crc5 = bytes(0, 0, 0, 0)

    /** RAR5 main archive header: size, type 1, [flags], extra fields, archive flags. */
    private fun main5(archiveFlags: Int, headerFlags: Int = 0, extra: ByteArray = ByteArray(0)) =
        sig5 + crc5 + bytes(0x06, 0x01, headerFlags) + extra + bytes(archiveFlags, 0x00)

    /** RAR4 main header: CRC, type 0x73, flags (little-endian), size 13. */
    private fun main4(flags: Int) = sig4 + bytes(0x00, 0x00, 0x73, flags and 0xFF, flags shr 8, 0x0D, 0x00)

    @Test
    fun rar5Plain() {
        assertEquals(RarHeader.Info(5, volume = false, solid = false, encryptedHeaders = false), RarHeader.parse(main5(0)))
    }

    @Test
    fun rar5SolidAndVolume() {
        assertEquals(RarHeader.Info(5, volume = false, solid = true, encryptedHeaders = false), RarHeader.parse(main5(0x04)))
        assertEquals(RarHeader.Info(5, volume = true, solid = false, encryptedHeaders = false), RarHeader.parse(main5(0x01)))
    }

    @Test
    fun rar5SkipsExtraAreaAndDataSizes() {
        // Header flags 0x01 | 0x02: extra area size 200 (two-byte vint), then data size 5.
        val info = RarHeader.parse(main5(0x05, headerFlags = 0x03, extra = bytes(0xC8, 0x01, 0x05)))
        assertEquals(RarHeader.Info(5, volume = true, solid = true, encryptedHeaders = false), info)
    }

    @Test
    fun rar5EncryptedHeaders() {
        // Archive encryption header (type 4) comes before the main header.
        val head = sig5 + crc5 + bytes(0x21, 0x04, 0x00, 0x00, 0x00, 0x0F)
        assertEquals(true, RarHeader.parse(head)?.encryptedHeaders)
    }

    @Test
    fun rar4Flags() {
        assertEquals(RarHeader.Info(4, volume = false, solid = false, encryptedHeaders = false), RarHeader.parse(main4(0)))
        assertEquals(RarHeader.Info(4, volume = true, solid = true, encryptedHeaders = false), RarHeader.parse(main4(0x0109)))
        assertEquals(true, RarHeader.parse(main4(0x0080))?.encryptedHeaders)
    }

    @Test
    fun notRar() {
        assertNull(RarHeader.parse("PK\u0003\u0004 not a rar".toByteArray()))
        assertNull(RarHeader.parse(sig5)) // cut right after the signature
        assertNull(RarHeader.parse(ByteArray(0)))
    }

    @Test
    fun refusals() {
        assertEquals(Archives.Reason.ENCRYPTED, RarHeader.refusal(RarHeader.parse(main4(0x0081))!!))
        assertEquals(Archives.Reason.MULTI_VOLUME, RarHeader.refusal(RarHeader.parse(main5(0x01))!!))
        assertNull(RarHeader.refusal(RarHeader.parse(main5(0x04))!!)) // junrar reads solid archives
        assertNull(RarHeader.refusal(RarHeader.parse(main4(0x0008))!!)) // solid RAR4 with one file still works
    }

    // ---- junrar's failures ----

    @Test
    fun junrarErrors() {
        assertEquals(Archives.Reason.ENCRYPTED, RarFailure.reasonFor(UnsupportedRarEncryptedException()))
        assertEquals(Archives.Reason.ENCRYPTED, RarFailure.reasonFor(WrongPasswordException()))
        assertEquals(Archives.Reason.MULTI_VOLUME, RarFailure.reasonFor(MissingNextVolumeException()))
        assertEquals(Archives.Reason.MEMORY, RarFailure.reasonFor(UnsupportedDictionarySizeException()))
        assertEquals(Archives.Reason.UNSUPPORTED, RarFailure.reasonFor(UnsupportedRarMethodException()))
        assertEquals(Archives.Reason.DAMAGED, RarFailure.reasonFor(CrcErrorException()))
        assertEquals(Archives.Reason.DAMAGED, RarFailure.reasonFor(CorruptHeaderException()))
    }

    @Test
    fun readErrorsOfTheFileStayReadErrors() {
        val io = IOException("the card was removed")
        assertSame(io, RarFailure.of(RarException(io)))
        // The file ending too soon is the archive's fault.
        assertEquals(Archives.Reason.DAMAGED, (RarFailure.of(RarException(EOFException())) as Archives.Unreadable).reason)
    }

    // ---- Opening: refused from the first header, before junrar ----

    private fun openRar(content: ByteArray): Archives.Reason {
        val f = tmp.newFile("jogo.rar").apply { writeBytes(content + ByteArray(100)) }
        RandomAccessFile(f, "r").channel.use { ch ->
            try {
                Archives.open(f.name, ch).close()
            } catch (e: Archives.Unreadable) {
                return e.reason
            }
        }
        fail("opened")
        throw AssertionError()
    }

    @Test
    fun openRefusesEncryptedHeaders() {
        assertEquals(Archives.Reason.ENCRYPTED, openRar(sig5 + crc5 + bytes(0x21, 0x04, 0x00, 0x00, 0x00, 0x0F)))
    }

    @Test
    fun openRefusesSplitArchives() {
        assertEquals(Archives.Reason.MULTI_VOLUME, openRar(main4(0x0101)))
    }

    @Test
    fun openRefusesWhatIsNotRar() {
        assertEquals(Archives.Reason.DAMAGED, openRar("PK\u0003\u0004".toByteArray()))
    }

    // ---- Real archives ----

    private fun fixture(name: String): File = File(tmp.newFolder(), name).also { f ->
        f.writeBytes(javaClass.getResourceAsStream("/rar/$name")!!.use { it.readBytes() })
    }

    private fun <T> withRar(name: String, memory: Long = RarArchive.heapBudget(), block: (Archives.Reader) -> T): T {
        val f = fixture(name)
        return RandomAccessFile(f, "r").channel.use { ch -> RarArchive.open(ch, memory).use(block) }
    }

    private fun reasonOpening(name: String, memory: Long = RarArchive.heapBudget()): Archives.Reason = try {
        withRar(name, memory) { }
        fail("opened $name")
        throw AssertionError()
    } catch (e: Archives.Unreadable) {
        e.reason
    }

    private fun readAll(r: Archives.Reader, only: (Archives.Item) -> Boolean = { true }): Map<String, ByteArray> {
        val got = LinkedHashMap<String, ByteArray>()
        r.read { item, content -> if (only(item)) got[item.path] = ByteArrayOutputStream().also { content.writeTo(it) }.toByteArray() }
        return got
    }

    private fun assertReadsTheGame(name: String) = withRar(name) { r ->
        assertEquals(game.map { (path, data) -> Archives.Item(path, data.size.toLong()) }, r.items)
        val got = readAll(r)
        for ((path, data) in game) assertEquals("$name: $path", String(data), String(got.getValue(path)))
    }

    @Test
    fun rar4() = assertReadsTheGame("rar4.rar")

    @Test
    fun rar4Solid() = assertReadsTheGame("rar4-solid.rar")

    @Test
    fun rar5() = assertReadsTheGame("rar5.rar")

    @Test
    fun rar5Solid() = assertReadsTheGame("rar5-solid.rar")

    @Test
    fun readsOneItemAndSkipsTheRest() {
        for (name in listOf("rar4-solid.rar", "rar5-solid.rar")) {
            // Solid: the last item needs the ones before it decoded, though nobody asked for them.
            val got = withRar(name) { r -> readAll(r) { it.name == "leia-me.txt" } }
            assertEquals(name, listOf("leia-me.txt"), got.keys.toList())
            assertEquals(name, String(readme), String(got.getValue("leia-me.txt")))
        }
    }

    @Test
    fun encryptedEntriesAreRefused() {
        assertEquals(Archives.Reason.ENCRYPTED, reasonOpening("rar4-encrypted.rar"))
        assertEquals(Archives.Reason.ENCRYPTED, reasonOpening("rar5-encrypted.rar"))
    }

    @Test
    fun damagedContentIsReportedWhenRead() {
        for (name in listOf("rar4-damaged.rar", "rar5-damaged.rar")) {
            withRar(name) { r ->
                try {
                    readAll(r)
                    fail("read $name")
                } catch (e: Archives.Unreadable) {
                    assertEquals(name, Archives.Reason.DAMAGED, e.reason)
                }
            }
        }
    }

    @Test
    fun cutInAHeaderIsRefusedBeforeExtracting() {
        assertEquals(Archives.Reason.DAMAGED, reasonOpening("rar4-cut-header.rar"))
    }

    @Test
    fun cutInTheDataIsDamagedWhenRead() {
        val reason = try {
            withRar("rar4-truncated.rar") { r -> readAll(r) }
            fail("read a cut archive")
            throw AssertionError()
        } catch (e: Archives.Unreadable) {
            e.reason
        }
        assertEquals(Archives.Reason.DAMAGED, reason)
    }

    @Test
    fun linksAreLeftOut() {
        for (name in listOf("rar4-links.rar", "rar5-links.rar")) {
            withRar(name) { r ->
                assertEquals(name, listOf(Archives.Item("leia-me.txt", readme.size.toLong())), r.items)
                assertEquals(name, listOf("leia-me.txt"), readAll(r).keys.toList())
            }
        }
    }

    @Test
    fun dictionaryBiggerThanTheMemoryIsRefused() {
        // The entry asks for a 2 MiB dictionary.
        assertEquals(Archives.Reason.MEMORY, reasonOpening("rar5-dictionary-2m.rar", memory = 1L shl 20))
        withRar("rar5-dictionary-2m.rar", memory = 4L shl 20) { r -> assertEquals(1, r.items.size) }
        // RAR4 always decodes with a 4 MiB window.
        assertEquals(Archives.Reason.MEMORY, reasonOpening("rar4.rar", memory = 1L shl 20))
    }

    /** What comes out of extracting a game into a destination that throws [failure]. */
    private fun thrownWriting(failure: Throwable): Throwable? = try {
        withRar("rar5.rar") { r ->
            r.read { item, content ->
                if (item.name == "Jogo (USA).bin") content.writeTo(object : OutputStream() {
                    override fun write(b: Int) = throw failure
                    override fun write(b: ByteArray, off: Int, len: Int) = throw failure
                })
            }
        }
        null
    } catch (t: Throwable) {
        t
    }

    @Test
    fun failuresOfTheDestinationAreNotTheArchives() {
        // A full disk, and a cancelled import (coroutines cancel with an IllegalStateException).
        val full = IOException("No space left on device")
        assertSame(full, thrownWriting(full))
        val cancelled = IllegalStateException("cancelled")
        assertSame(cancelled, thrownWriting(cancelled))
    }

    @Test
    fun theChannelIsLeftToItsOwner() {
        val f = fixture("rar5.rar")
        RandomAccessFile(f, "r").channel.use { ch ->
            RarArchive.open(ch).close()
            assertTrue(ch.isOpen)
        }
    }
}
