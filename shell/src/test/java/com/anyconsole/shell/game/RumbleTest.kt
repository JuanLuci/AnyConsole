package com.anyconsole.shell.game

import org.junit.Assert.assertEquals
import org.junit.Test

class RumbleTest {

    @Test
    fun forcaDeUmMotorSo() {
        assertEquals(0, Rumble.amplitude(-1))
        assertEquals(0, Rumble.amplitude(0))
        // Strong at max, weak off.
        assertEquals(255, Rumble.amplitude(0xFF00))
        // Only the weak one: vibrates less.
        assertEquals(170, Rumble.amplitude(0x00FF))
        assertEquals(1, Rumble.amplitude(0x0001))
        // Both: the larger one wins.
        assertEquals(128, Rumble.amplitude(0x8040))
        assertEquals(170, Rumble.amplitude(0x10FF))
    }

    @Test
    fun velocidadesDoMenu() {
        assertEquals(1.5f, nextSpeed(1f))
        assertEquals(1f, nextSpeed(SPEEDS.last()))
        // A value not in the list goes back to the start.
        assertEquals(1f, nextSpeed(7f))
    }
}
