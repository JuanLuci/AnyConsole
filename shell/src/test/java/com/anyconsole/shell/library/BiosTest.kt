package com.anyconsole.shell.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BiosTest {

    /** Começo de uma BIOS de PS2 de mentira: o romdir com RESET e ROMDIR em 0x2700. */
    private fun ps2Head(): ByteArray {
        val b = ByteArray(Bios.HEAD)
        fun put(at: Int, s: String) = s.toByteArray().copyInto(b, at)
        put(0x2700, "RESET")
        put(0x2710, "ROMDIR")
        put(0x2720, "EXTINFO")
        return b
    }

    private fun ps1Head(): ByteArray = ByteArray(Bios.HEAD).also {
        "Sony Computer Entertainment Inc.".toByteArray().copyInto(it, 0x108)
    }

    @Test
    fun ps2ByContentWhateverTheName() {
        val m = Bios.identify("SCPH-70012.BIN", 4L shl 20, ps2Head())
        assertEquals(setOf("ps2"), m?.consoles)
        assertEquals("pcsx2/bios/SCPH-70012.BIN", m?.path)
        assertEquals("pcsx2/bios/ps2 bios.bin", Bios.identify("ps2 bios", 4L shl 20, ps2Head())?.path)
    }

    @Test
    fun ps2NeedsTheRomdir() {
        assertNull(Bios.identify("SCPH-70012.bin", 4L shl 20, ByteArray(Bios.HEAD)))
        // RESET sem os zeros depois do nome não é o romdir.
        val b = ps2Head().also { it[0x2705] = 'X'.code.toByte() }
        assertFalse(Bios.isPs2(b))
    }

    @Test
    fun ps1ByContent() {
        val m = Bios.identify("scph5501.bin", Bios.PS1_SIZE, ps1Head())
        assertTrue("ps1" in m!!.consoles)
        assertEquals("scph5501.bin", m.path)
        // Uma trilha de jogo de PS1 do mesmo tamanho não tem o texto da Sony.
        assertNull(Bios.identify("Track 02.bin", Bios.PS1_SIZE, ByteArray(Bios.HEAD)))
    }

    @Test
    fun namedOnesNeedTheRightSize() {
        assertEquals("dc/dc_boot.bin", Bios.identify("DC_BOOT.BIN", 2048L * 1024, ByteArray(16))?.path)
        assertNull(Bios.identify("dc_boot.bin", 1000, ByteArray(16)))
        assertEquals(setOf("saturn"), Bios.identify("sega_101.bin", 512L * 1024, ByteArray(16))?.consoles)
        assertEquals("syscard3.pce", Bios.identify("syscard3.pce", 262144, ByteArray(16))?.path)
    }

    @Test
    fun candidatesAreCheap() {
        assertTrue(Bios.isCandidate("SCPH-70012.bin", 4L shl 20))
        assertTrue(Bios.isCandidate("scph1001.bin", Bios.PS1_SIZE))
        assertTrue(Bios.isCandidate("bios7.bin", -1))
        // Jogos não são lidos à toa.
        assertFalse(Bios.isCandidate("Black.iso", 3_919_609_856))
        assertFalse(Bios.isCandidate("Track 01.bin", 700_000_000))
        assertFalse(Bios.isCandidate("jogo.gba", 4L shl 20))
    }
}
