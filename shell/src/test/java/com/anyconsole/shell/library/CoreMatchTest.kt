package com.anyconsole.shell.library

import com.anyconsole.shell.CoreInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CoreMatchTest {

    private fun core(name: String, console: String, vararg exts: String) =
        CoreInfo("com.anyconsole.core.$name", "$name.Service", name, console, exts.toList(), "1")

    private val pcsx = core("pcsx", "ps1", "cue", "exe", "iso", "pbp")
    private val dosbox = core("dosbox", "dos", "zip", "exe", "com")
    private val ppsspp = core("ppsspp", "psp", "iso", "cso", "pbp")
    private val cores = listOf(pcsx, dosbox, ppsspp)

    /** Arquivo de mentira: só os trechos dados existem, completados com zeros. */
    private fun file(vararg parts: Pair<Long, ByteArray>): (Long, Int) -> ByteArray? = { offset, n ->
        parts.firstOrNull { it.first == offset }?.second?.copyOf(n)
    }

    private fun sniff(name: String, vararg parts: Pair<Long, ByteArray>) = CoreMatch.sniff(name, file(*parts))

    @Test
    fun exeGoesByHeader() {
        assertEquals("ps1", sniff("demo.exe", 0L to "PS-X EXE".toByteArray()))
        assertEquals("dos", sniff("JOGO.EXE", 0L to byteArrayOf('M'.code.toByte(), 'Z'.code.toByte(), 0x90.toByte())))
        assertNull(sniff("x.exe", 0L to byteArrayOf(1, 2, 3)))
        assertEquals(listOf(pcsx), CoreMatch.candidates("demo.exe", cores, "ps1"))
        assertEquals(listOf(dosbox), CoreMatch.candidates("JOGO.EXE", cores, "dos"))
    }

    @Test
    fun isoGoesByVolumeSystemId() {
        assertEquals("psp", sniff("jogo.iso", 0x8008L to "PSP GAME   ".toByteArray()))
        assertEquals("ps1", sniff("jogo.iso", 0x8008L to "PLAYSTATION".toByteArray()))
        assertNull(sniff("jogo.iso", 0x8008L to "WIN32      ".toByteArray()))
        assertEquals(listOf(ppsspp), CoreMatch.candidates("jogo.iso", cores, "psp"))
    }

    @Test
    fun pbpGoesByPsar() {
        val head = ByteArray(0x28).also {
            "\u0000PBP".toByteArray().copyInto(it)
            it[0x25] = 0x10 // DATA.PSAR em 0x1000
        }
        assertEquals("ps1", sniff("EBOOT.PBP", 0L to head, 0x1000L to "PSISOIMG0000".toByteArray()))
        assertEquals("ps1", sniff("EBOOT.PBP", 0L to head, 0x1000L to "PSTITLEIMG".toByteArray()))
        assertEquals("psp", sniff("EBOOT.PBP", 0L to head, 0x1000L to ByteArray(4)))
        assertNull(sniff("EBOOT.PBP", 0L to "nada".toByteArray()))
    }

    @Test
    fun otherExtensionsAreNotSniffed() {
        assertNull(sniff("jogo.zip", 0L to "PS-X EXE".toByteArray()))
        assertEquals(listOf(pcsx, dosbox), CoreMatch.candidates("x.exe", cores, null))
    }
}
