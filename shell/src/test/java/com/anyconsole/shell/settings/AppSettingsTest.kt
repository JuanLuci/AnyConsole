package com.anyconsole.shell.settings

import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppSettingsTest {

    @Test
    fun overridesFallBackToTheGeneralView() {
        val base = GameView(ImageScale.INTEGER, sharp = true, sound = true)
        assertEquals(base, GameOverrides().over(base))
        assertEquals(GameView(ImageScale.STRETCH, sharp = true, sound = false), GameOverrides(ImageScale.STRETCH, sound = false).over(base))
        assertTrue(GameOverrides().isEmpty)
        assertFalse(GameOverrides(sharp = false).isEmpty)
    }

    @Test
    fun viewBecomesContractOptions() {
        val o = GameView(ImageScale.INTEGER, sharp = true, sound = false).options()
        assertEquals("integer", o[ICore.OPTION_SCALE])
        assertEquals("sharp", o[ICore.OPTION_FILTER])
        assertEquals("off", o[ICore.OPTION_AUDIO])
        assertEquals("smooth", GameView().options()[ICore.OPTION_FILTER])
    }

    @Test
    fun scaleCyclesAndParses() {
        assertEquals(ImageScale.INTEGER, ImageScale.FIT.next())
        assertEquals(ImageScale.FIT, ImageScale.STRETCH.next())
        assertEquals(ImageScale.STRETCH, ImageScale.of("stretch"))
        assertNull(ImageScale.of("bogus"))
    }

    @Test
    fun cyclePassesThroughDefault() {
        val values = ImageScale.entries
        assertEquals(ImageScale.FIT, cycle(null, values))
        assertEquals(ImageScale.INTEGER, cycle(ImageScale.FIT, values))
        assertNull(cycle(ImageScale.STRETCH, values))
        assertEquals(true, cycle(false, listOf(false, true)))
        assertNull(cycle(true, listOf(false, true)))
    }
}
