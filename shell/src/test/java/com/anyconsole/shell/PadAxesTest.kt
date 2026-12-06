package com.anyconsole.shell

import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Test

class PadAxesTest {

    @Test
    fun hatIsTheDpad() {
        assertEquals(ICore.BUTTON_RIGHT, PadAxes.dpad(1f, 0f, 0f, 0f))
        assertEquals(ICore.BUTTON_UP or ICore.BUTTON_LEFT, PadAxes.dpad(-1f, -1f, 0f, 0f))
        assertEquals(ICore.BUTTON_DOWN, PadAxes.dpad(0f, 1f, 0f, 0f))
        assertEquals(0, PadAxes.dpad(0f, 0f, 0f, 0f))
    }

    @Test
    fun leftStickPastTheThresholdIsTheDpadToo() {
        assertEquals(ICore.BUTTON_LEFT, PadAxes.dpad(0f, 0f, -0.8f, 0.1f))
        assertEquals(ICore.BUTTON_DOWN or ICore.BUTTON_RIGHT, PadAxes.dpad(0f, 0f, 0.6f, 0.6f))
        // Folga do centro: o analógico em repouso nunca está em zero exato.
        assertEquals(0, PadAxes.dpad(0f, 0f, 0.2f, -0.3f))
    }
}
