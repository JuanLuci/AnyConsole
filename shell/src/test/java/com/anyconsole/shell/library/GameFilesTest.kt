package com.anyconsole.shell.library

import org.junit.Assert.assertEquals
import org.junit.Test

class GameFilesTest {

    private fun group(files: Map<String, String?>) =
        GameFiles.group(files.keys.toList(), { it }, { files[it] })

    @Test
    fun cueTakesItsTracks() {
        val g = group(
            mapOf(
                "Jogo (USA).cue" to """
                    FILE "Jogo (USA) (Track 1).bin" BINARY
                      TRACK 01 MODE2/2352
                    FILE "Jogo (USA) (Track 2).bin" BINARY
                      TRACK 02 AUDIO
                """.trimIndent(),
                "Jogo (USA) (Track 1).bin" to null,
                "jogo (usa) (track 2).BIN" to null,
            ),
        )
        assertEquals(1, g.size)
        assertEquals("Jogo (USA).cue", g[0].main)
        assertEquals(listOf("Jogo (USA) (Track 1).bin", "jogo (usa) (track 2).BIN"), g[0].extras)
        assertEquals(emptyList<String>(), g[0].missing)
    }

    @Test
    fun m3uTakesDiscsAndTheirTracks() {
        val g = group(
            mapOf(
                "CD1.cue" to "FILE \"CD1.bin\" BINARY",
                "CD2.cue" to "FILE CD2.bin BINARY",
                "CD1.bin" to null,
                "CD2.bin" to null,
                "Jogo.m3u" to "# discos\nCD1.cue\r\nCD2.cue\n",
            ),
        )
        assertEquals(1, g.size)
        assertEquals("Jogo.m3u", g[0].main)
        assertEquals(setOf("CD1.cue", "CD2.cue", "CD1.bin", "CD2.bin"), g[0].extras.toSet())
    }

    @Test
    fun missingTracksAreReported() {
        val g = group(mapOf("Jogo.cue" to "FILE \"Jogo.bin\" BINARY\nFILE \"Jogo (2).bin\" BINARY", "Jogo.bin" to null))
        assertEquals(listOf("Jogo (2).bin"), g.single().missing)
    }

    @Test
    fun looseFilesAreSeparateGames() {
        val g = group(mapOf("a.gba" to null, "b.nes" to null))
        assertEquals(listOf("a.gba", "b.nes"), g.map { it.main })
        assertEquals(listOf(emptyList<String>(), emptyList()), g.map { it.extras })
    }

    @Test
    fun gdiAndCcdReferences() {
        assertEquals(
            listOf("track01.bin", "track 02.raw"),
            GameFiles.references("j.gdi", "2\n1 0 4 2352 track01.bin 0\n2 600 0 2352 \"track 02.raw\" 0\n"),
        )
        assertEquals(listOf("Jogo.img", "Jogo.sub"), GameFiles.references("Jogo.ccd", "[CloneCD]"))
        // A missing .sub isn't an error.
        assertEquals(emptyList<String>(), group(mapOf("Jogo.ccd" to "", "Jogo.img" to null)).single().missing)
    }
}
