package com.anyconsole.shell.game

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class SaveStatesTest {

    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun slotsStartEmptyAndKeepWhatWasSaved() {
        val s = SaveStates(tmp.root, "content://jogo.gba", "runtime/mgba")
        assertEquals(SaveStates.SLOTS, s.slots().size)
        assertTrue(s.slots().all { it.empty })
        s.save(2, byteArrayOf(1, 2, 3))
        assertArrayEquals(byteArrayOf(1, 2, 3), s.load(2))
        assertTrue(!s.slots()[2].empty && s.slots()[0].empty)
        // Gravar de novo troca o conteúdo e não deixa temporário.
        s.save(2, byteArrayOf(9))
        assertArrayEquals(byteArrayOf(9), s.load(2))
        assertEquals(listOf("slot2.state"), s.dir.list()!!.toList())
        assertNull(s.load(0))
    }

    @Test
    fun eachCoreHasItsOwnStates() {
        // Estado de um core não abre em outro: chaves diferentes.
        assertNotEquals(SaveStates.key("jogo", "a"), SaveStates.key("jogo", "b"))
        assertNotEquals(SaveStates.key("jogo1", "a"), SaveStates.key("jogo2", "a"))
        assertEquals(SaveStates.key("jogo", "a"), SaveStates.key("jogo", "a"))
    }
}
