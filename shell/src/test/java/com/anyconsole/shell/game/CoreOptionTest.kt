package com.anyconsole.shell.game

import org.junit.Assert.assertEquals
import org.junit.Test

class CoreOptionTest {

    @Test
    fun parsesTheCoreList() {
        val json = """[{"key":"a","desc":"Filtro \"NTSC\"","value":"on","values":["off","on"]},""" +
            """{"key":"b","desc":"","value":"x","values":["x"]}]"""
        assertEquals(
            listOf(
                CoreOption("a", "Filtro \"NTSC\"", "on", listOf("off", "on")),
                CoreOption("b", "b", "x", listOf("x")),
            ),
            CoreOption.parse(json),
        )
    }

    @Test
    fun skipsBrokenEntriesAndGarbage() {
        assertEquals(emptyList<CoreOption>(), CoreOption.parse("não é json"))
        assertEquals(emptyList<CoreOption>(), CoreOption.parse(null))
        assertEquals(
            listOf("ok"),
            CoreOption.parse("""[{"key":"","values":["1"]},{"key":"semvalores","values":[]},3,{"key":"ok","values":["1"]}]""").map { it.key },
        )
    }

    @Test
    fun nextWrapsAround() {
        val o = CoreOption("k", "K", "2", listOf("1", "2", "3"))
        assertEquals("3", o.next())
        assertEquals("1", o.copy(value = "3").next())
        // Value not in the list: starts from the first.
        assertEquals("1", o.copy(value = "?").next())
    }
}
