package com.anyconsole.shell.touch

import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TouchTrackerTest {

    private val w = 2400f
    private val h = 1080f
    private val dp = 2.75f

    private fun tracker(console: String) = TouchTracker().apply { controls = TouchLayout.layout(console, w, h, dp) }

    private fun TouchTracker.control(label: String) = controls.first { it.label == label }

    @Test
    fun stickIsFloatingAndFollowsTheFinger() {
        val t = tracker("psp")
        val s = t.controls.first { it.kind == TouchLayout.Kind.STICK }
        // Encosta fora do centro: o centro passa a ser ali, então o valor começa em zero.
        val x0 = s.cx + s.r * 0.6f
        val y0 = s.cy
        t.down(1, x0, y0)
        assertEquals(TouchTracker.Output(), t.output())
        // Metade do curso pra direita.
        t.move(1, x0 + s.r * 0.4f, y0)
        assertEquals(0.5f, t.output().lx, 0.001f)
        // Passou do curso: fica no círculo de raio 1.
        t.move(1, x0 + s.r * 3, y0 + s.r * 3)
        val o = t.output()
        assertEquals(1f, kotlin.math.hypot(o.lx, o.ly), 0.001f)
        assertEquals(0, o.bits)
        t.up(1)
        assertEquals(TouchTracker.Output(), t.output())
    }

    @Test
    fun rightStickAndLeftStickAreSeparate() {
        val t = tracker("ps2")
        val (l, r) = t.controls.filter { it.kind == TouchLayout.Kind.STICK }.sortedBy { it.stick }
        t.down(1, l.cx, l.cy)
        t.down(2, r.cx, r.cy)
        t.move(1, l.cx, l.cy - l.r * 0.8f)
        t.move(2, r.cx - r.r * 0.8f, r.cy)
        val o = t.output()
        assertEquals(-1f, o.ly, 0.001f)
        assertEquals(-1f, o.rx, 0.001f)
        assertEquals(0f, o.lx, 0.001f)
        assertEquals(0f, o.ry, 0.001f)
    }

    @Test
    fun fingerOnDpadStaysThereAndButtonsSlide() {
        val t = tracker("snes")
        val d = TouchLayout.dpadOf(t.controls)!!
        t.down(1, d.cx + d.r * 0.8f, d.cy)
        assertEquals(ICore.BUTTON_RIGHT, t.output().bits)
        // Escorregou pra longe: continua no direcional.
        t.move(1, d.cx + d.r * 3, d.cy)
        assertEquals(ICore.BUTTON_RIGHT, t.output().bits)

        val b = t.control("B")
        val a = t.control("A")
        t.down(2, b.cx, b.cy)
        assertEquals(ICore.BUTTON_RIGHT or ICore.BUTTON_A, t.output().bits)
        // Desliza do B pro A.
        t.move(2, a.cx, a.cy)
        assertEquals(ICore.BUTTON_RIGHT or ICore.BUTTON_B, t.output().bits)
        t.clear()
        assertEquals(0, t.output().bits)
    }

    @Test
    fun n64CButtonsPushTheRightStick() {
        val t = tracker("n64")
        val up = t.control("C▲")
        t.down(1, up.cx, up.cy)
        assertEquals(-1f, t.output().ry, 0.001f)
        assertEquals(0, t.output().bits)
        assertTrue(up in t.pressedControls())
        // Entre C▲ e C▶: os dois, na diagonal (o vetor fica no círculo).
        val right = t.control("C▶")
        t.move(1, (up.cx + right.cx) / 2, (up.cy + right.cy) / 2)
        val o = t.output()
        assertTrue(o.rx > 0.5f && o.ry < -0.5f)
        assertEquals(1f, kotlin.math.hypot(o.rx, o.ry), 0.001f)
    }

    @Test
    fun zNextToTheStickIsAButtonNotTheStick() {
        val t = tracker("n64")
        val z = t.control("Z")
        t.down(1, z.cx, z.cy)
        assertEquals(ICore.BUTTON_L2, t.output().bits)
        assertEquals(0f, t.output().lx, 0f)
    }
}
