package com.anyconsole.shell.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Quais compactados entram inteiros em vez de extraídos ([Importer.keepsWhole]). */
class KeepsWholeTest {

    private fun items(vararg names: Pair<String, Long>) = names.map { (n, s) -> Archives.Item(n, s) }

    private val romset = items(
        "sf2_09.bin" to 512L * 1024,
        "sf2_18.11c" to 128L * 1024,
        "sf2_19.12c" to 128L * 1024,
        "sf2-5m.4a" to 512L * 1024,
    )

    @Test
    fun dosZipEntraInteiroComOuSemArcade() {
        val dos = items("JOGO/JOGO.EXE" to 100_000L, "JOGO/DADOS.DAT" to 5_000L)
        assertTrue(Importer.keepsWhole(dos, arcade = false))
        assertTrue(Importer.keepsWhole(dos, arcade = true))
    }

    @Test
    fun romsetDeArcadeSoComCoreDeArcade() {
        assertTrue(Importer.keepsWhole(romset, arcade = true))
        assertFalse(Importer.keepsWhole(romset, arcade = false))
    }

    @Test
    fun romDeConsoleSozinhaEDiscoComFolhaSaoExtraidos() {
        assertFalse(Importer.keepsWhole(items("Jogo (USA).sfc" to 2_097_152L), arcade = true))
        val disco = items("Jogo (Track 1).bin" to 500_000_000L, "Jogo (Track 2).bin" to 30_000_000L, "Jogo.cue" to 200L)
        assertFalse(Importer.keepsWhole(disco, arcade = true))
    }

    @Test
    fun pacoteDeBiosEExtraido() {
        val bios = items("SCPH-70012.bin" to 4L * 1024 * 1024, "SCPH-39001.bin" to 4L * 1024 * 1024)
        assertFalse(Importer.keepsWhole(bios, arcade = true))
        assertFalse(Importer.keepsWhole(items("sega_101.bin" to 512L * 1024, "mpr-17933.bin" to 512L * 1024), arcade = true))
    }

    @Test
    fun biosDeArcadeVaiInteiraPraPastaDoMame() {
        assertTrue(Bios.isNamed("NeoGeo.zip"))
        assertFalse(Bios.isNamed("sf2.zip"))
        val m = Bios.identify("neogeo.zip", 2_000_000L, ByteArray(16))
        assertEquals("mame/bios/neogeo.zip", m?.path)
        assertEquals(setOf("arcade"), m?.consoles)
    }

    @Test
    fun biosDoYabaSanshiro() {
        assertEquals(setOf("saturn"), Bios.identify("saturn_bios.bin", 512L * 1024, ByteArray(16))?.consoles)
    }
}
