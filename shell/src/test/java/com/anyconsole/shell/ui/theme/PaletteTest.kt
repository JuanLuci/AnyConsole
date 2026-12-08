package com.anyconsole.shell.ui.theme

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

class PaletteTest {

    private fun hex(c: Int) = PaletteMath.toHex(c)

    /** Maximum per-channel difference between two colors. */
    private fun distance(a: Int, b: Int): Int =
        listOf(16, 8, 0).maxOf { abs(((a shr it) and 0xFF) - ((b shr it) and 0xFF)) }

    @Test
    fun graphiteStaysCloseToTheOriginalTokens() {
        val d = PaletteMath.derive(Presets.Graphite)
        // Values from design.md before palettes. The original grays were
        // hand-tinted slightly blue; the mix gives neutral grays, so the blue
        // ends up as much as 16 steps lower.
        assertTrue(hex(d.surfaceRaised), distance(d.surfaceRaised, 0xFF1E222A.toInt()) <= 3)
        assertTrue(hex(d.line), distance(d.line, 0xFF2A2F39.toInt()) <= 6)
        assertTrue(hex(d.textSecondary), distance(d.textSecondary, 0xFFA4AAB7.toInt()) <= 16)
        assertTrue(hex(d.textMuted), distance(d.textMuted, 0xFF6E7483.toInt()) <= 16)
        assertEquals("#101216", hex(d.onAccent))
        assertTrue(d.isDark)
    }

    @Test
    fun presetsAreReadable() {
        for (p in Presets.all) {
            assertTrue(p.id, PaletteMath.issues(p).isEmpty())
            val d = PaletteMath.derive(p)
            assertTrue("${p.id} onAccent", PaletteMath.contrast(d.onAccent, d.accent) >= 4.5)
            assertTrue("${p.id} textSecondary", PaletteMath.contrast(d.textSecondary, p.background) >= 4.5)
        }
        assertFalse(PaletteMath.derive(Presets.Paper).isDark)
    }

    @Test
    fun contrastMatchesWcag() {
        assertEquals(21.0, PaletteMath.contrast(0xFF000000.toInt(), -1), 0.01)
        assertEquals(1.0, PaletteMath.contrast(0xFF777777.toInt(), 0xFF777777.toInt()), 0.0001)
    }

    @Test
    fun unreadableTextBlocksSaving() {
        val bad = Presets.Graphite.with(PaletteSlot.Text, 0xFF16191F.toInt())
        val issues = PaletteMath.issues(bad)
        assertEquals(listOf(PaletteIssue.TextUnreadable), issues.filter { it.blocksSave })
    }

    @Test
    fun accentLikeBackgroundWarnsAboutFocus() {
        val p = Presets.Graphite.with(PaletteSlot.Accent, 0xFF1A1D24.toInt())
        assertTrue(PaletteIssue.FocusHardToSee in PaletteMath.issues(p))
        // Even so, the button text stays readable.
        val d = PaletteMath.derive(p)
        assertTrue(PaletteMath.contrast(d.onAccent, d.accent) >= 4.5)
    }

    @Test
    fun onAccentFallsBackToBlackOrWhite() {
        // Mid accent, with mid background and text too: neither one works.
        val on = PaletteMath.onColor(0xFF3366FF.toInt(), 0xFF4466EE.toInt(), 0xFF5577DD.toInt())
        assertTrue(on == -1 || on == 0xFF000000.toInt())
    }

    @Test
    fun parsesHex() {
        assertEquals(0xFFFF8800.toInt(), PaletteMath.parseHex("#FF8800"))
        assertEquals(0xFFFF8800.toInt(), PaletteMath.parseHex("ff8800"))
        assertEquals(0xFFAABBCC.toInt(), PaletteMath.parseHex("#abc"))
        assertNull(PaletteMath.parseHex("#12345"))
        assertNull(PaletteMath.parseHex("GG0000"))
        assertNull(PaletteMath.parseHex(""))
    }

    @Test
    fun hsvRoundTrips() {
        for (c in listOf(0xFF101216, 0xFFEEF0F4, 0xFFFF8F57, 0xFF2D57C8, 0xFF62D6A0, 0xFF000000, 0xFFFFFFFF)) {
            val (h, s, v) = PaletteMath.toHsv(c.toInt()).toList()
            assertTrue(hex(c.toInt()), distance(PaletteMath.fromHsv(h, s, v), c.toInt()) <= 1)
        }
        assertEquals("#FF0000", hex(PaletteMath.fromHsv(360f, 1f, 1f)))
    }

    @Test
    fun withKeepsColorsOpaque() {
        val p = Presets.Graphite.with(PaletteSlot.Background, 0x00123456)
        assertEquals(0xFF123456.toInt(), p.background)
    }
}
