package com.anyconsole.shell.library

import org.apache.commons.compress.archivers.sevenz.SevenZOutputFile
import org.apache.commons.compress.archivers.zip.ZipArchiveEntry
import org.apache.commons.compress.archivers.zip.ZipArchiveOutputStream
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.io.RandomAccessFile

class ArchivesTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private val files = linkedMapOf(
        "Jogo/Jogo (USA).cue" to "FILE \"Jogo (USA).bin\" BINARY".toByteArray(),
        "Jogo/Jogo (USA).bin" to ByteArray(300_000) { (it % 251).toByte() },
        "leia-me.txt" to "oi".toByteArray(),
    )

    private fun zip(): File = tmp.newFile("jogo.zip").also { f ->
        ZipArchiveOutputStream(f).use { out ->
            out.putArchiveEntry(ZipArchiveEntry("Jogo/"))
            out.closeArchiveEntry()
            for ((name, data) in files) {
                out.putArchiveEntry(ZipArchiveEntry(name))
                out.write(data)
                out.closeArchiveEntry()
            }
        }
    }

    private fun sevenZ(): File = tmp.newFile("jogo.7z").also { f ->
        f.delete()
        SevenZOutputFile(f).use { out ->
            for ((name, data) in files) {
                val tmpFile = tmp.newFile().apply { writeBytes(data) }
                out.putArchiveEntry(out.createArchiveEntry(tmpFile, name))
                out.write(data)
                out.closeArchiveEntry()
            }
        }
    }

    private fun readAll(f: File, skip: Set<String> = emptySet()): Map<String, ByteArray> {
        val got = LinkedHashMap<String, ByteArray>()
        RandomAccessFile(f, "r").channel.use { ch ->
            Archives.open(f.name, ch).use { r ->
                assertEquals(files.keys.toList(), r.items.map { it.path })
                assertEquals(files.values.map { it.size.toLong() }, r.items.map { it.size })
                r.read { item, content -> if (item.name !in skip) got[item.path] = java.io.ByteArrayOutputStream().also { content.writeTo(it) }.toByteArray() }
            }
        }
        return got
    }

    @Test
    fun zipListsAndReadsInOrder() {
        val got = readAll(zip())
        for ((name, data) in files) assertEquals(name, data.toList(), got.getValue(name).toList())
    }

    @Test
    fun sevenZListsAndReadsInOrder() {
        val got = readAll(sevenZ())
        for ((name, data) in files) assertEquals(name, data.toList(), got.getValue(name).toList())
    }

    @Test
    fun sevenZSkippingAnItemStillReadsTheNext() {
        // The .7z is solid: skipping the track must not break what comes after.
        val got = readAll(sevenZ(), skip = setOf("Jogo (USA).bin"))
        assertEquals("oi", String(got.getValue("leia-me.txt")))
    }

    @Test
    fun namesWithoutFolders() {
        assertEquals("Jogo (USA).bin", Archives.Item("Jogo/Jogo (USA).bin", 1).name)
        assertEquals(true, Archives.isArchive("Black.7z"))
        assertEquals(false, Archives.isArchive("Black.iso"))
    }
}
