package com.anyconsole.shell.touch

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Locale

class TouchEditsTest {

    private val consoles = listOf(
        "a2600", "nes", "gb", "gbc", "gba", "sms", "gg", "pce", "md", "snes", "nds", "dos",
        "ps1", "psp", "ps2", "n64", "gc", "wii",
    )

    @Test
    fun everyControlHasItsOwnKey() {
        for (console in consoles) for ((w, h) in listOf(2400f to 1080f, 1080f to 2400f)) {
            val keys = TouchLayout.layout(console, w, h, 2.75f).map(TouchEdits::key)
            assertEquals("repeated key in $console ${w}x$h: $keys", keys.size, keys.toSet().size)
        }
    }

    @Test
    fun applyMovesAndScalesOnlyTheEditedControl() {
        val base = TouchLayout.layout("gba", 2400f, 1080f, 2.75f)
        val a = base.first { it.label == "A" }
        val edits = mapOf(TouchEdits.key(a) to ControlEdit(dx = -0.1f, dy = 0.05f, scale = 1.5f))
        val out = TouchEdits.apply(base, edits, 2400f, 1080f)
        val moved = out.first { it.label == "A" }
        assertEquals(a.cx - 240f, moved.cx, 0.01f)
        assertEquals(a.cy + 54f, moved.cy, 0.01f)
        assertEquals(a.r * 1.5f, moved.r, 0.01f)
        assertEquals(base.filter { it.label != "A" }, out.filter { it.label != "A" })
    }

    @Test
    fun applyKeepsCentersOnScreenAndClampsScale() {
        val base = TouchLayout.layout("nes", 2400f, 1080f, 2.75f)
        val edits = base.associate { TouchEdits.key(it) to ControlEdit(dx = 5f, dy = -5f, scale = 9f) }
        for ((b, c) in base.zip(TouchEdits.apply(base, edits, 2400f, 1080f))) {
            if (b.kind == TouchLayout.Kind.MENU) {
                assertEquals("the menu does not change", b, c)
                continue
            }
            assertTrue(c.cx in 0f..2400f && c.cy in 0f..1080f)
            assertEquals(b.r * TouchEdits.MAX_SCALE, c.r, 0.01f)
        }
    }

    @Test
    fun encodeDecodeRoundTripSkipsUntouched() {
        val edits = mapOf("ROUND:A:16:0" to ControlEdit(0.1f, -0.2f, 1.2f), "ROUND:B:32:0" to ControlEdit())
        val text = TouchEdits.encode(edits)
        assertEquals(mapOf("ROUND:A:16:0" to ControlEdit(0.1f, -0.2f, 1.2f)), TouchEdits.decode(text))
        assertEquals(emptyMap<String, ControlEdit>(), TouchEdits.decode("lixo"))
        assertEquals(emptyMap<String, ControlEdit>(), TouchEdits.decode(null))
    }

    @Test
    fun modosIdaEVolta() {
        val modes = mapOf(
            "ROUND:R2:2048:0" to ControlMode(turbo = true),
            "PILL:L2:1024:0" to ControlMode(toggle = true, hidden = true),
            "ROUND:R1:512:0" to ControlMode(),
        )
        val back = TouchEdits.decodeModes(TouchEdits.encodeModes(modes))
        // The default mode isn't stored.
        assertEquals(modes - "ROUND:R1:512:0", back)
        assertEquals(emptyMap<String, ControlMode>(), TouchEdits.decodeModes("lixo"))
    }

    @Test
    fun proximaSensibilidadeVolta() {
        assertEquals(1.5f, AimPrefs.next(AimPrefs.SENSITIVITIES, 1f))
        assertEquals(0.25f, AimPrefs.next(AimPrefs.SENSITIVITIES, 3f))
        val en = Locale.forLanguageTag("en")
        val pt = Locale.forLanguageTag("pt-BR")
        assertEquals("×1.5", AimPrefs.sensitivityLabel(1.5f, en))
        assertEquals("×1,5", AimPrefs.sensitivityLabel(1.5f, pt))
        assertEquals("×0.25", AimPrefs.sensitivityLabel(0.25f, en))
        assertEquals("×0,25", AimPrefs.sensitivityLabel(0.25f, pt))
        assertEquals("×2", AimPrefs.sensitivityLabel(2f, en))
        assertEquals("×2", AimPrefs.sensitivityLabel(2f, pt))
        assertEquals("15%", AimPrefs.percentLabel(0.15f))
    }
}
