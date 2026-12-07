package com.anyconsole.shell.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Console de um disco pela trilha de dados do .cue ([CoreMatch.sniffCueData]). */
class CueDataTest {

    private fun mem(data: ByteArray): (Long, Int) -> ByteArray? = { offset, n ->
        if (offset + n <= data.size) data.copyOfRange(offset.toInt(), offset.toInt() + n) else null
    }

    private fun ByteArray.putLe(at: Int, v: Int) {
        for (k in 0 until 4) this[at + k] = (v ushr (8 * k)).toByte()
    }

    /** Setores de 2048 bytes em setores brutos (2352), com [header] bytes antes dos dados e [lead] setores antes. */
    private fun raw(cooked: ByteArray, header: Int, lead: Int = 0): ByteArray {
        val sectors = cooked.size / 2048
        val out = ByteArray((lead + sectors) * 2352)
        for (s in 0 until sectors) cooked.copyInto(out, (lead + s) * 2352 + header, s * 2048, (s + 1) * 2048)
        return out
    }

    /** Setores de dados com [text] em [at] (deslocamento nos dados). */
    private fun data(sectors: Int, at: Int, text: String) = ByteArray(sectors * 2048).also { text.toByteArray().copyInto(it, at) }

    /** ISO 9660 mínimo com um arquivo na raiz (e "PLAYSTATION" no volume, se [ps]). */
    private fun iso(file: String, content: String, ps: Boolean): ByteArray {
        val d = ByteArray(22 * 2048)
        if (ps) "PLAYSTATION".toByteArray().copyInto(d, 0x8008)
        val root = 0x8000 + 156
        d.putLe(root + 2, 20)
        d.putLe(root + 10, 2048)
        val rec = 20 * 2048
        val id = "$file;1"
        d[rec] = (33 + id.length).toByte()
        d.putLe(rec + 2, 21)
        d.putLe(rec + 10, content.length)
        d[rec + 32] = id.length.toByte()
        id.toByteArray().copyInto(d, rec + 33)
        content.toByteArray().copyInto(d, 21 * 2048)
        return d
    }

    private fun sniff(sheet: String, vararg files: Pair<String, ByteArray>): String? {
        val byName = files.toMap()
        return CoreMatch.sniffCueData(sheet) { name -> byName[name]?.let { mem(it) } }
    }

    private val single = "FILE \"Jogo (Track 1).bin\" BINARY\n  TRACK 01 MODE1/2352\n    INDEX 01 00:00:00\n" +
        "FILE \"Jogo (Track 2).bin\" BINARY\n  TRACK 02 AUDIO\n    INDEX 01 00:00:00\n"

    @Test
    fun megaCdESaturnPeloSetorZero() {
        assertEquals("segacd", sniff(single, "Jogo (Track 1).bin" to raw(data(1, 0, "SEGADISCSYSTEM  "), 16)))
        assertEquals("saturn", sniff(single, "Jogo (Track 1).bin" to raw(data(1, 0, "SEGA SEGASATURN "), 16)))
    }

    @Test
    fun pcEngineEPcFxComAudioAntes() {
        val sheet = "FILE \"a.bin\" BINARY\r\n  TRACK 01 AUDIO\r\n    INDEX 01 00:00:00\r\n" +
            "FILE \"b.bin\" BINARY\r\n  TRACK 02 MODE1/2352\r\n    INDEX 00 00:00:00\r\n    INDEX 01 00:02:00\r\n"
        // INDEX 01 em 00:02:00: os dados começam 150 setores dentro do arquivo.
        assertEquals("pce", sniff(sheet, "b.bin" to raw(data(2, 2048 + 0x20, "PC Engine CD-ROM SYSTEM"), 16, lead = 150)))
        assertEquals("pcfx", sniff(sheet, "b.bin" to raw(data(1, 0, "PC-FX:Hu_CD-ROM "), 16, lead = 150)))
    }

    @Test
    fun trilhaDeDadosNoMeioDoMesmoArquivo() {
        val sheet = "FILE \"jogo.bin\" BINARY\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n  TRACK 02 MODE1/2352\n    INDEX 01 00:00:10\n"
        assertEquals("pcfx", sniff(sheet, "jogo.bin" to raw(data(1, 0, "PC-FX:Hu_CD-ROM "), 16, lead = 10)))
    }

    @Test
    fun playStationENeoGeoCdPeloVolume() {
        val ps2 = iso("SYSTEM.CNF", "BOOT2 = cdrom0:\\SLUS_200.00;1", ps = true)
        val mode2 = "FILE \"jogo.bin\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n"
        assertEquals("ps2", sniff(mode2, "jogo.bin" to raw(ps2, 24)))
        assertEquals("ps1", sniff(mode2, "jogo.bin" to raw(iso("SYSTEM.CNF", "BOOT = cdrom:\\SCUS_000.01;1", ps = true), 24)))
        val neo = "FILE \"neo.iso\" BINARY\n  TRACK 01 MODE1/2048\n    INDEX 01 00:00:00\n"
        assertEquals("neocd", sniff(neo, "neo.iso" to iso("IPL.TXT", "TITLE.SYS,0,0", ps = false)))
    }

    @Test
    fun semTrilhaOuSemArquivo() {
        assertNull(sniff(single))
        assertNull(sniff("FILE \"a.bin\" BINARY\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n", "a.bin" to ByteArray(4096)))
        assertNull(sniff(single, "Jogo (Track 1).bin" to raw(data(1, 0, "NADA"), 16)))
    }

    @Test
    fun isoDeMegaCd() {
        val disc = data(1, 0, "SEGADISCSYSTEM  ")
        assertEquals("segacd", CoreMatch.sniff("jogo.iso", mem(disc)))
    }
}
