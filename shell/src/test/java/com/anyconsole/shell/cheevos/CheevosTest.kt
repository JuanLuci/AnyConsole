package com.anyconsole.shell.cheevos

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CheevosTest {

    @Test
    fun consolePelaExtensao() {
        assertEquals(7, Cheevos.consoleId("nes", "nes"))
        assertEquals(81, Cheevos.consoleId("nes", "FDS"))
        assertEquals(6, Cheevos.consoleId("gb", "gbc"))
        assertEquals(8, Cheevos.consoleId("pce", "pce"))
        assertEquals(76, Cheevos.consoleId("pce", "cue"))
        assertEquals(21, Cheevos.consoleId("ps2", "iso"))
        assertEquals(0, Cheevos.consoleId("3do", "iso"))
        assertEquals(0, Cheevos.consoleId(null, null))
    }

    @Test
    fun leOsPedidosEOsAvisos() {
        val json = """{"active":true,"requests":[{"id":3,"url":"https://retroachievements.org/dorequest.php","post":"r=ping","type":"application/x-www-form-urlencoded"}],""" +
            """"events":[{"kind":1,"id":42,"title":"Primeira","description":"Pegue a moeda","points":5,"badge":"https://media.retroachievements.org/b.png","extra":""}]}"""
        val p = Cheevos.parsePoll(json)!!
        assertTrue(p.active)
        assertEquals(listOf(Cheevos.Request(3, "https://retroachievements.org/dorequest.php", "r=ping", "application/x-www-form-urlencoded")), p.requests)
        assertEquals(Cheevos.Kind.UNLOCKED, p.events.single().kind)
        assertEquals("Primeira", p.events.single().title)
        assertEquals(5, p.events.single().points)
        // Core without achievements, or an old core.
        assertNull(Cheevos.parsePoll("{}"))
        assertNull(Cheevos.parsePoll(null))
    }

    @Test
    fun listaComOsQueFaltamPrimeiro() {
        val json = """{"hardcore":true,"items":[""" +
            """{"id":1,"title":"A","description":"a","points":10,"unlocked":true,"badge":"","progress":"","bucket":2},""" +
            """{"id":2,"title":"B","description":"b","points":5,"unlocked":false,"badge":"","progress":"3/10","bucket":1}]}"""
        val a = Cheevos.parseList(json)!!
        assertTrue(a.hardcore)
        assertEquals(listOf("B", "A"), a.items.map { it.title })
        assertEquals(1, a.unlocked)
        assertEquals(10, a.points)
        assertEquals(15, a.total)
        assertEquals("3/10", a.items[0].progress)
        assertNull(Cheevos.parseList("{}"))
    }

    @Test
    fun resumoDoJogo() {
        assertArrayEquals(intArrayOf(3, 20, 15, 200), Cheevos.parseSummary("3/20 15/200"))
        assertNull(Cheevos.parseSummary(""))
    }

    @Test
    fun respostaDoLogin() {
        assertEquals(Cheevos.Login.Ok("Fulano", "abc123"), Cheevos.parseLogin("""{"Success":true,"User":"Fulano","Token":"abc123","Score":10}"""))
        assertEquals(
            Cheevos.Login.Failed("Invalid User/Password combination. Please try again"),
            Cheevos.parseLogin("""{"Success":false,"Error":"Invalid User/Password combination. Please try again","Code":"invalid_credentials"}"""),
        )
        assertEquals(Cheevos.Login.Failed(null), Cheevos.parseLogin("não é json"))
    }
}
