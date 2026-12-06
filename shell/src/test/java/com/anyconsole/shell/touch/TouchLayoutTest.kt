package com.anyconsole.shell.touch

import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TouchLayoutTest {

    // Celular deitado: 2400 x 1080, 2,75 px por dp.
    private val w = 2400f
    private val h = 1080f
    private val dp = 2.75f

    private fun labels(console: String) = TouchLayout.layout(console, w, h, dp).filter { it.label.isNotEmpty() }.map { it.label }

    @Test
    fun eachConsoleGetsItsOwnButtons() {
        assertEquals(listOf("B", "A", "SELECT", "START"), labels("nes"))
        assertEquals(listOf("B", "A", "L", "R", "SELECT", "START"), labels("gba"))
        assertEquals(listOf("A", "B", "C", "START"), labels("md"))
        assertEquals(listOf("△", "□", "✕", "○", "L1", "R1", "L2", "R2", "SELECT", "START"), labels("ps1"))
        assertEquals(listOf("●", "START"), labels("a2600"))
    }

    @Test
    fun everythingFitsOnScreenAndNothingOverlaps() {
        for (console in listOf("nes", "gba", "snes", "md", "ps1", "ps2", "nds", "sms", "pce", "a2600", "dos", "n64", "gc", "saturn", "dc", "")) {
            for ((cw, ch) in listOf(w to h, h to w, 1280f to 720f)) {
                val cs = TouchLayout.layout(console, cw, ch, dp)
                for (c in cs) {
                    val halfH = if (c.kind == TouchLayout.Kind.PILL) c.halfH else c.r
                    assertTrue("$console ${c.label} fora da tela", c.cx - c.r >= 0 && c.cx + c.r <= cw && c.cy - halfH >= 0 && c.cy + halfH <= ch)
                }
                for (i in cs.indices) for (j in i + 1 until cs.size) {
                    val a = cs[i]
                    val b = cs[j]
                    val ah = if (a.kind == TouchLayout.Kind.PILL) a.halfH else a.r
                    val bh = if (b.kind == TouchLayout.Kind.PILL) b.halfH else b.r
                    val round = a.kind != TouchLayout.Kind.PILL && b.kind != TouchLayout.Kind.PILL
                    val apart = if (round) {
                        kotlin.math.hypot(a.cx - b.cx, a.cy - b.cy) >= a.r + b.r
                    } else {
                        kotlin.math.abs(a.cx - b.cx) >= a.r + b.r || kotlin.math.abs(a.cy - b.cy) >= ah + bh
                    }
                    assertTrue("$console: ${a.label} e ${b.label} se sobrepõem em ${cw}x$ch", apart)
                }
            }
        }
    }

    @Test
    fun nesAIsTheRightButton() {
        val cs = TouchLayout.layout("nes", w, h, dp)
        val a = cs.first { it.label == "A" }
        val b = cs.first { it.label == "B" }
        assertTrue(a.cx > b.cx)
        // Posicional: o botão da direita é o BUTTON_B do ICore (o A do RetroPad).
        assertEquals(ICore.BUTTON_B, TouchLayout.buttonAt(cs, a.cx, a.cy)?.bits)
        assertEquals(ICore.BUTTON_A, TouchLayout.buttonAt(cs, b.cx, b.cy)?.bits)
        assertNull(TouchLayout.buttonAt(cs, w / 2, h / 3))
    }

    @Test
    fun dpadHasEightDirectionsAndADeadZone() {
        val d = TouchLayout.dpadOf(TouchLayout.layout("nes", w, h, dp))!!
        val r = d.r
        assertEquals(0, TouchLayout.dpadBits(d, d.cx + r * 0.1f, d.cy, anywhere = false))
        assertEquals(ICore.BUTTON_RIGHT, TouchLayout.dpadBits(d, d.cx + r * 0.8f, d.cy + r * 0.1f, anywhere = false))
        assertEquals(ICore.BUTTON_UP, TouchLayout.dpadBits(d, d.cx, d.cy - r * 0.8f, anywhere = false))
        assertEquals(ICore.BUTTON_DOWN or ICore.BUTTON_LEFT, TouchLayout.dpadBits(d, d.cx - r * 0.6f, d.cy + r * 0.6f, anywhere = false))
        // Longe do direcional: só conta se o dedo começou nele.
        assertEquals(0, TouchLayout.dpadBits(d, d.cx + r * 3, d.cy, anywhere = false))
        assertEquals(ICore.BUTTON_RIGHT, TouchLayout.dpadBits(d, d.cx + r * 3, d.cy, anywhere = true))
    }
}
