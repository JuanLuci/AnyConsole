package com.anyconsole.shell.game

import android.view.KeyEvent
import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PadMappingTest {

    @Test
    fun defaultCoversEveryEditorButtonOnce() {
        assertEquals(PadMapping.BUTTONS.toSet(), PadMapping.DEFAULT.values.toSet())
        assertEquals(PadMapping.BUTTONS.size, PadMapping.DEFAULT.size)
    }

    @Test
    fun assignMovesTheKeyAndFreesTheOldOne() {
        // Trocar A e B: X do controle vai pro A; o BUTTON_A antigo do A fica solto.
        val m = PadMapping.assigned(PadMapping.DEFAULT, ICore.BUTTON_A, KeyEvent.KEYCODE_BUTTON_X)
        assertEquals(ICore.BUTTON_A, m[KeyEvent.KEYCODE_BUTTON_X])
        assertNull(m[KeyEvent.KEYCODE_BUTTON_A])
        assertTrue("X do RetroPad ficou sem tecla", ICore.BUTTON_X !in m.values)
        assertEquals(1, m.values.count { it == ICore.BUTTON_A })
    }

    @Test
    fun encodeDecodeRoundTrip() {
        val m = PadMapping.assigned(PadMapping.DEFAULT, ICore.BUTTON_START, KeyEvent.KEYCODE_ENTER)
        assertEquals(m, PadMapping.decode(PadMapping.encode(m)))
        assertNull(PadMapping.decode(null))
        assertEquals(emptyMap<Int, Int>(), PadMapping.decode(""))
        // Lixo e bit que não é botão somem.
        assertEquals(mapOf(66 to ICore.BUTTON_A), PadMapping.decode("66:16,x:1,7:3,9"))
    }

    @Test
    fun keyNameIsShort() {
        assertEquals("L1", PadMapping.keyName(0, "KEYCODE_BUTTON_L1"))
        assertEquals("SPACE", PadMapping.keyName(0, "KEYCODE_SPACE"))
    }

    @Test
    fun systemKeysAreReserved() {
        assertTrue(PadMapping.reserved(KeyEvent.KEYCODE_BACK))
        assertTrue(PadMapping.reserved(KeyEvent.KEYCODE_BUTTON_MODE))
        assertTrue(!PadMapping.reserved(KeyEvent.KEYCODE_BUTTON_A))
    }
}
