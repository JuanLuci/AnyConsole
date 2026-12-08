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
        // Writing again replaces the content and leaves no temporary file.
        s.save(2, byteArrayOf(9))
        assertArrayEquals(byteArrayOf(9), s.load(2))
        assertEquals(listOf("slot2.state"), s.dir.list()!!.toList())
        assertNull(s.load(0))
    }

    /** Fake API 5 core (state through the binder call): returns [state] and keeps what it loaded. */
    private class FakeCore(var state: ByteArray) : com.anyconsole.core.ICore.Default() {
        var loaded: ByteArray? = null
        override fun saveState(): ByteArray = state
        override fun loadState(state: ByteArray?) {
            loaded = state
        }
    }

    @Test
    fun desfazerSalvarVoltaOSlot() {
        val s = SaveStates(tmp.root, "jogo", "core")
        s.save(0, byteArrayOf(1))
        val core = FakeCore(byteArrayOf(2))
        assertTrue(s.saveFrom(core, 5, 0))
        assertArrayEquals(byteArrayOf(2), s.load(0))
        s.undo(core, 5, SaveStates.Undo.Save(0))
        assertArrayEquals(byteArrayOf(1), s.load(0))
        // Slot that was empty: undo deletes it.
        assertTrue(s.saveFrom(core, 5, 3))
        s.undo(core, 5, SaveStates.Undo.Save(3))
        assertNull(s.load(3))
    }

    @Test
    fun desfazerCarregarVoltaProAntes() {
        val s = SaveStates(tmp.root, "jogo", "core")
        s.save(1, byteArrayOf(7))
        val core = FakeCore(byteArrayOf(5))
        assertTrue(s.loadInto(core, 5, 1))
        assertArrayEquals(byteArrayOf(7), core.loaded)
        assertTrue(s.undo(core, 5, SaveStates.Undo.Load))
        assertArrayEquals(byteArrayOf(5), core.loaded)
    }

    @Test
    fun automaticoSalvaECarrega() {
        val s = SaveStates(tmp.root, "jogo", "core")
        val core = FakeCore(byteArrayOf(4, 2))
        assertTrue(!s.hasAuto())
        assertTrue(!s.loadAuto(core, 5))
        assertTrue(s.saveAuto(core, 5))
        assertTrue(s.hasAuto())
        assertTrue(s.loadAuto(core, 5))
        assertArrayEquals(byteArrayOf(4, 2), core.loaded)
        // The auto state doesn't take a slot.
        assertTrue(s.slots().all { it.empty })
        assertEquals("a/b", SaveStates.coreKey(null, "a", "b"))
        assertEquals("mgba", SaveStates.coreKey("mgba", "a", "b"))
    }

    @Test
    fun eachCoreHasItsOwnStates() {
        // One core's state doesn't open in another: different keys.
        assertNotEquals(SaveStates.key("jogo", "a"), SaveStates.key("jogo", "b"))
        assertNotEquals(SaveStates.key("jogo1", "a"), SaveStates.key("jogo2", "a"))
        assertEquals(SaveStates.key("jogo", "a"), SaveStates.key("jogo", "a"))
    }
}
