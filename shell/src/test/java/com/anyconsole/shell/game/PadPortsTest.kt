package com.anyconsole.shell.game

import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PadPortsTest {

    @Test
    fun cadaControleViraUmJogadorNaOrdem() {
        val p = PadPorts()
        assertEquals(0, p.portOf(7))
        assertEquals(1, p.portOf(3))
        assertEquals(0, p.portOf(7))
        assertEquals(2, p.portOf(9))
        assertEquals(3, p.portOf(11))
        // Five controllers: the fifth is left out.
        assertNull(p.portOf(12))
        assertEquals(listOf(7 to 0, 3 to 1, 9 to 2, 11 to 3), p.players())
    }

    @Test
    fun desconectarLiberaAVaga() {
        val p = PadPorts()
        p.portOf(1)
        p.portOf(2)
        p.pad(0).buttons = ICore.BUTTON_A
        p.forget(1)
        assertEquals(0, p.pad(0).buttons)
        assertNull(p.deviceAt(0))
        // The next new controller takes the free slot, and player 2 stays player 2.
        assertEquals(0, p.portOf(5))
        assertEquals(1, p.assigned(2))
        p.reset()
        assertNull(p.assigned(2))
        assertEquals(0, p.portOf(2))
    }

    @Test
    fun atalhos() {
        assertEquals(Hotkey.FAST_FORWARD, Hotkey.of(ICore.BUTTON_R1))
        assertEquals(Hotkey.MENU, Hotkey.of(ICore.BUTTON_START))
        assertNull(Hotkey.of(ICore.BUTTON_A))
        assertEquals(true, Hotkey.REWIND.hold)
        assertEquals(false, Hotkey.QUICK_SAVE.hold)
    }
}
