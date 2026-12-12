package com.anyconsole.shell.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayInputStream
import java.io.InputStream
import java.io.RandomAccessFile

/**
 * libarchive is native code built for Android, so it can't run here. These tests
 * cover what is around it: the extension, the first header (built by hand from the
 * format description, no real .rar files), the error mapping and the reader logic
 * over a fake [Entries].
 */
class RarArchiveTest {

    @get:Rule
    val tmp = TemporaryFolder()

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
        assertNull(RarHeader.refusal(RarHeader.parse(main5(0x04))!!)) // libarchive reads solid RAR5
        assertNull(RarHeader.refusal(RarHeader.parse(main4(0x0008))!!)) // solid RAR4 with one file still works
    }

    @Test
    fun libarchiveErrors() {
        val plain5 = RarHeader.Info(5, volume = false, solid = false, encryptedHeaders = false)
        val solid4 = RarHeader.Info(4, volume = false, solid = true, encryptedHeaders = false)
        assertEquals(Archives.Reason.ENCRYPTED, RarHeader.reasonFor(plain5, "RAR encryption support unavailable"))
        assertEquals(Archives.Reason.ENCRYPTED, RarHeader.reasonFor(plain5, "Passphrase required for this entry"))
        assertEquals(Archives.Reason.MULTI_VOLUME, RarHeader.reasonFor(plain5, "Can't find next volume"))
        assertEquals(Archives.Reason.UNSUPPORTED, RarHeader.reasonFor(solid4, "RAR solid archive support unavailable"))
        assertEquals(Archives.Reason.UNSUPPORTED, RarHeader.reasonFor(solid4, "Truncated input file"))
        assertEquals(Archives.Reason.UNSUPPORTED, RarHeader.reasonFor(plain5, "Unsupported compression method for RAR file"))
        assertEquals(Archives.Reason.DAMAGED, RarHeader.reasonFor(plain5, "Checksum error in data"))
        assertEquals(Archives.Reason.DAMAGED, RarHeader.reasonFor(plain5, null))
    }

    // ---- Opening: refused before any native code runs ----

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

    // ---- Reader over the entries ----

    private class Fake(private val entries: List<Pair<Entries.Entry, ByteArray>>) : Entries {
        var at = -1
        var closed = false

        override fun next(): Entries.Entry? = entries.getOrNull(++at)?.first

        override fun data(): InputStream = ByteArrayInputStream(entries[at].second)

        override fun close() {
            closed = true
        }
    }

    private fun file(path: String, data: ByteArray) = Entries.Entry(path, data.size.toLong(), isFile = true, encrypted = false) to data

    private val track = ByteArray(300_000) { (it % 251).toByte() }
    private val entries = listOf(
        Entries.Entry("Jogo", 0, isFile = false, encrypted = false) to ByteArray(0),
        file("Jogo\\Jogo (USA).cue", "FILE \"Jogo (USA).bin\" BINARY".toByteArray()),
        file("Jogo\\Jogo (USA).bin", track),
        file("/leia-me.txt", "oi".toByteArray()),
    )

    @Test
    fun listsFilesOnlyWithCleanPaths() {
        val opened = ArrayList<Fake>()
        val reader = EntryReader { Fake(entries).also { opened += it } }
        assertEquals(
            listOf(
                Archives.Item("Jogo/Jogo (USA).cue", 28),
                Archives.Item("Jogo/Jogo (USA).bin", 300_000),
                Archives.Item("leia-me.txt", 2),
            ),
            reader.items,
        )
        assertTrue(opened.single().closed)
    }

    @Test
    fun readsOneItemAndSkipsTheRest() {
        val reader = EntryReader { Fake(entries) }
        val got = HashMap<String, ByteArray>()
        val seen = ArrayList<Archives.Item>()
        reader.read { item, input ->
            seen += item
            if (item.name == "Jogo (USA).bin") got[item.path] = input.readBytes()
        }
        // The same items as the list, so the importer can match them.
        assertEquals(reader.items, seen)
        assertEquals(track.toList(), got.getValue("Jogo/Jogo (USA).bin").toList())
    }

    @Test
    fun encryptedEntryIsRefused() {
        val locked = entries + (Entries.Entry("segredo.iso", 10, isFile = true, encrypted = true) to ByteArray(10))
        try {
            EntryReader { Fake(locked) }
            fail("listed an encrypted entry")
        } catch (e: Archives.Unreadable) {
            assertEquals(Archives.Reason.ENCRYPTED, e.reason)
        }
    }
}
