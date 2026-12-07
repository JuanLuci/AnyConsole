package com.anyconsole.shell.game

import org.junit.Assert.assertEquals
import org.junit.Test

class RumbleTest {

    @Test
    fun forcaDeUmMotorSo() {
        assertEquals(0, Rumble.amplitude(-1))
        assertEquals(0, Rumble.amplitude(0))
        // Forte no máximo, fraco parado.
        assertEquals(255, Rumble.amplitude(0xFF00))
        // Só o fraco: vibra menos.
        assertEquals(170, Rumble.amplitude(0x00FF))
        assertEquals(1, Rumble.amplitude(0x0001))
        // Os dois: vale o maior.
        assertEquals(128, Rumble.amplitude(0x8040))
        assertEquals(170, Rumble.amplitude(0x10FF))
    }

    @Test
    fun velocidadesDoMenu() {
        assertEquals(1.5f, nextSpeed(1f))
        assertEquals(1f, nextSpeed(SPEEDS.last()))
        // Valor fora da lista volta pro começo.
        assertEquals(1f, nextSpeed(7f))
    }
}
