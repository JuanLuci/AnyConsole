package com.anyconsole.shell.library

import com.anyconsole.shell.ui.library.searchMatches
import com.anyconsole.shell.ui.library.searchKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CoversTest {

    @Test
    fun enderecoDoAcervo() {
        val urls = Covers.urls("snes", "Super Mario World (USA).sfc", "Super Mario World")
        assertEquals(
            "https://thumbnails.libretro.com/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System/Named_Boxarts/Super%20Mario%20World%20%28USA%29.png",
            urls.first(),
        )
        // Name with a region: tries it and the title, without inventing regions for the file.
        assertEquals(listOf("Super Mario World (USA)", "Super Mario World", "Super Mario World (USA)", "Super Mario World (World)").distinct(), Covers.candidates("Super Mario World (USA).sfc", "Super Mario World"))
    }

    @Test
    fun semRegiaoTentaAsComuns() {
        val c = Covers.candidates("Sonic.md", "Sonic")
        assertEquals("Sonic", c[0])
        assertTrue("Sonic (USA)" in c)
        assertTrue("Sonic (Japan)" in c)
    }

    @Test
    fun caracteresTrocados() {
        assertEquals("Ren _ Stimpy_ Time Warp", Covers.libretroName("Ren & Stimpy: Time Warp"))
    }

    @Test
    fun sistemaPelaExtensao() {
        assertEquals("Nintendo - Game Boy Color", Covers.system("gb", "Zelda.gbc"))
        assertEquals("Nintendo - Game Boy", Covers.system("gb", "Tetris.gb"))
        assertEquals("SNK - Neo Geo Pocket Color", Covers.system("ngp", "x.ngc"))
        assertNull(Covers.system("desconhecido", "x.bin"))
        assertTrue(Covers.urls("desconhecido", "x.bin", "x").isEmpty())
    }

    @Test
    fun buscaSemAcento() {
        assertEquals("pokemon", searchKey("Pokémon"))
        assertTrue(searchMatches("pokemon", "Pokémon Emerald"))
        assertTrue(searchMatches("fus MET", "Metroid Fusion"))
        assertTrue(!searchMatches("mario", "Metroid Fusion"))
        assertTrue(!searchMatches("   ", "Metroid Fusion"))
    }
}
