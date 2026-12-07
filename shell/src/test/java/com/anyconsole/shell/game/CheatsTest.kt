package com.anyconsole.shell.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CheatsTest {

    @Test
    fun guardaEVolta() {
        val list = listOf(Cheat("Vidas", "SXIOPO"), Cheat("Pulo \"alto\"", "AAAA-BBBB", enabled = false))
        assertEquals(list, Cheats.decode(Cheats.encode(list)))
        assertEquals(emptyList<Cheat>(), Cheats.decode(null))
        assertEquals(emptyList<Cheat>(), Cheats.decode("lixo"))
    }

    @Test
    fun soOsLigadosVaoProCore() {
        val list = listOf(
            Cheat("a", " 8009C6E4 0063 "),
            Cheat("b", "XXXX", enabled = false),
            Cheat("c", "8009C6E4 0063\n8009C6E6 0001"),
        )
        assertEquals(listOf("8009C6E4 0063", "8009C6E4 0063+8009C6E6 0001"), Cheats.codes(list))
    }

    @Test
    fun arquivoChtDoLibretro() {
        val cht = """
            cheats = 3

            cheat0_desc = "Vidas infinitas"
            cheat0_code = "SXIOPO"
            cheat0_enable = false

            cheat1_desc = "Sem nome"
            cheat1_code = ""
            cheat1_enable = false

            cheat2_code = "APZLGG+APZLGK"
            cheat2_enable = true
        """.trimIndent()
        assertEquals(
            listOf(Cheat("Vidas infinitas", "SXIOPO", enabled = false), Cheat("APZLGG+APZLGK", "APZLGG+APZLGK", enabled = true)),
            Cheats.parseCht(cht),
        )
        assertEquals(emptyList<Cheat>(), Cheats.parseCht("nada aqui"))
    }

    @Test
    fun discosDoCore() {
        val d = Discs.parse("""{"index":1,"count":3,"labels":["Disc 1",null,""]}""")!!
        assertEquals(1, d.index)
        assertEquals(3, d.count)
        assertEquals(listOf("Disc 1", null, null), d.labels)
        // Sem rótulos: todos null.
        assertEquals(listOf(null, null), Discs.parse("""{"index":0,"count":2}""")!!.labels)
        assertNull(Discs.parse("{}"))
        assertNull(Discs.parse(null))
    }
}
