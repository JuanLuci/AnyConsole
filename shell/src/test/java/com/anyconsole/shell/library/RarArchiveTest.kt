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
import java.security.MessageDigest
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlin.random.Random

/**
 * junrar is plain Java, so these tests open real .rar files (in `resources/rar`).
 *
 * - `rar4*`, `rar5*` (except the ones below): made with the official `rar` tool
 *   (`-m5`, so compressed) for this project. Made-up content: two text files and
 *   `games/test.gba`, generated data that is not a game.
 * - `rar4-links`, `rar5-links`, `rar5-dictionary-2m`, `rar4-cut-header`: built by hand
 *   from RARLAB's format descriptions, for what the tool can't make on purpose.
 */
class RarArchiveTest {

    @get:Rule
    val tmp = TemporaryFolder()

    /** SHA-256 of the content of the archives made with `rar`. */
    private val content = mapOf(
        "games/test.gba" to "ff56545607d45f75f88da51dd384c6ee7f3222402f254fc45a638dda20572baa",
        "games/more/notes.txt" to "03bf64dcb3df167034e89fc8bb42ff4adc19593c1bf40d13c05f1c78f4784197",
        "readme.txt" to "2dca0e06b8821851db6f4f13e0abf182f9431c93f6594f8ecc2c198ddec73929",
    )
    private val sizes = mapOf("games/test.gba" to 65_569L, "games/more/notes.txt" to 40_000L, "readme.txt" to 6_000L)

    private val withContent = listOf("rar4.rar", "rar4-ppmd.rar", "rar4-solid.rar", "rar5.rar", "rar5-solid.rar")

    /** The text in the hand-built archives. */
    private val readme = "Arquivo de teste do AnyConsole: so texto.\n".toByteArray()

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
        f.writeBytes(bytesOf(name))
    }

    private fun bytesOf(name: String) = javaClass.getResourceAsStream("/rar/$name")!!.use { it.readBytes() }

    private fun <T> withRar(name: String, memory: Long = RarArchive.heapBudget(), block: (Archives.Reader) -> T): T =
        withRar(fixture(name), memory, block)

    private fun <T> withRar(f: File, memory: Long = RarArchive.heapBudget(), block: (Archives.Reader) -> T): T =
        RandomAccessFile(f, "r").channel.use { ch -> RarArchive.open(ch, memory).use(block) }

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

    private fun sha256(b: ByteArray) = MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) }

    @Test
    fun compressedArchivesExtractToTheRightContent() {
        for (name in withContent) {
            withRar(name) { r ->
                assertEquals(name, sizes, r.items.associate { it.path to it.size })
                assertEquals(name, content, readAll(r).mapValues { sha256(it.value) })
            }
        }
    }

    @Test
    fun readingOnlyTheLastItemWorks() {
        for (name in withContent) {
            // In the solid ones, the items before it are decoded without being asked for.
            withRar(name) { r ->
                val last = r.items.last()
                val got = readAll(r) { it == last }
                assertEquals(name, listOf(last.path), got.keys.toList())
                assertEquals(name, content.getValue(last.path), sha256(got.getValue(last.path)))
            }
        }
    }

    @Test
    fun passwordProtectedArchivesAreRefused() {
        assertEquals(Archives.Reason.ENCRYPTED, reasonOpening("rar4-password.rar"))
        assertEquals(Archives.Reason.ENCRYPTED, reasonOpening("rar5-password.rar"))
        assertEquals(Archives.Reason.ENCRYPTED, reasonOpening("rar5-password-names.rar"))
    }

    @Test
    fun partsOfASplitArchiveAreRefused() {
        assertEquals(Archives.Reason.MULTI_VOLUME, reasonOpening("rar5-split.part1.rar"))
        assertEquals(Archives.Reason.MULTI_VOLUME, reasonOpening("rar5-split.part2.rar"))
    }

    @Test
    fun cutInAHeaderIsRefusedBeforeExtracting() {
        assertEquals(Archives.Reason.DAMAGED, reasonOpening("rar4-cut-header.rar"))
    }

    /**
     * Opens and reads [bytes] as a .rar: either all of it comes out right, or it ends
     * in [Archives.Unreadable]. Anything else (another exception, wrong content without
     * an error, a read that doesn't end) fails, named after [case].
     */
    private fun survives(case: String, bytes: ByteArray) {
        val f = File(tmp.root, "case.rar").apply { writeBytes(bytes) }
        val pool = Executors.newSingleThreadExecutor()
        try {
            val result = pool.submit<Map<String, String>?> {
                try {
                    withRar(f) { r -> readAll(r).mapValues { sha256(it.value) } }
                } catch (e: Archives.Unreadable) {
                    null
                }
            }
            val got = try {
                result.get(10, TimeUnit.SECONDS)
            } catch (e: TimeoutException) {
                fail("$case: still reading after 10 s")
                return
            } catch (e: ExecutionException) {
                throw AssertionError("$case: ${e.cause}", e.cause)
            }
            if (got != null) assertEquals("$case: read without an error, so it must be right", content, got)
        } finally {
            pool.shutdownNow()
        }
    }

    @Test
    fun damagedCompressedDataEndsInUnreadable() {
        val random = Random(4)
        for (name in withContent) {
            val good = bytesOf(name)
            repeat(150) { round ->
                val bad = good.copyOf()
                val changes = 1 + random.nextInt(4)
                val at = IntArray(changes) { random.nextInt(bad.size) }
                for (i in at) bad[i] = (bad[i].toInt() xor (1 + random.nextInt(255))).toByte()
                survives("$name, round $round, bytes changed at ${at.toList()}", bad)
            }
            repeat(60) {
                val length = random.nextInt(good.size)
                survives("$name, cut at $length of ${good.size}", good.copyOf(length))
            }
        }
    }

    @Test
    fun linksAreLeftOut() {
        for (name in listOf("rar4-links.rar", "rar5-links.rar")) {
            withRar(name) { r ->
                assertEquals(name, listOf(Archives.Item("leia-me.txt", readme.size.toLong())), r.items)
                assertEquals(name, String(readme), String(readAll(r).getValue("leia-me.txt")))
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
                if (item.name == "test.gba") content.writeTo(object : OutputStream() {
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
