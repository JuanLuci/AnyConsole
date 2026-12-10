package com.anyconsole.shell.touch

import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
        // Touches down off-center: the center becomes that spot, so the value starts at zero.
        val x0 = s.cx + s.r * 0.6f
        val y0 = s.cy
        t.down(1, x0, y0)
        assertEquals(TouchTracker.Output(), t.output())
        // Half the travel to the right.
        t.move(1, x0 + s.r * 0.4f, y0)
        assertEquals(0.5f, t.output().lx, 0.001f)
        // Past the travel: stays on the unit circle.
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
        // Slid far away: stays on the D-pad.
        t.move(1, d.cx + d.r * 3, d.cy)
        assertEquals(ICore.BUTTON_RIGHT, t.output().bits)

        val b = t.control("B")
        val a = t.control("A")
        t.down(2, b.cx, b.cy)
        assertEquals(ICore.BUTTON_RIGHT or ICore.BUTTON_A, t.output().bits)
        // Slides from B to A.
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
        // Between C▲ and C▶: both, diagonally (the vector stays on the circle).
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

    // ---- Aim, stick anywhere and per-button modes ----

    private fun fps(modes: Map<String, ControlMode> = emptyMap(), aim: AimPrefs = AimPrefs()) = tracker("ps2").apply {
        width = w
        config = aim.config(dp, modes)
    }

    /** A free spot in the right half, far from the buttons and the stick. */
    private val freeRight get() = w * 0.62f to h * 0.4f

    @Test
    fun arrastarAreaLivreDaDireitaMira() {
        val t = fps(aim = AimPrefs(antiDeadzone = 0f))
        val (x, y) = freeRight
        assertEquals(emptyList<TouchLayout.Control>(), TouchLayout.buttonsAt(t.controls, x, y))
        t.down(1, x, y, 0)
        assertEquals(TouchTracker.Output(), t.output(0))
        // 0.5 dp/ms to the right over several events: the stick gets close to 0.5.
        var px = x
        for (k in 1..10) {
            px += 0.5f * dp * 4
            t.move(1, px, y, k * 4L)
        }
        val o = t.output(40)
        assertEquals(0.5f, o.rx, 0.01f)
        assertEquals(0f, o.ry, 0.001f)
        assertTrue(t.needsTick())
        // Finger still: after LOOK_IDLE_MS the stick returns to center.
        assertEquals(0f, t.output(40 + TouchTracker.LOOK_IDLE_MS + 1).rx, 0.001f)
        t.up(1)
        assertEquals(TouchTracker.Output(), t.output(100))
    }

    @Test
    fun apontarComODedo() {
        val t = fps().apply {
            height = h
            config = config.copy(pointer = true)
        }
        val (x, y) = freeRight
        t.down(1, x, y, 0)
        var o = t.output(0)
        assertTrue(o.pointerDown)
        assertEquals(0.62f, o.px, 0.001f)
        assertEquals(0.4f, o.py, 0.001f)
        // Doesn't aim: the free area points.
        assertEquals(0f, o.rx, 0.001f)
        t.move(1, w * 0.1f, h * 0.9f, 8)
        o = t.output(8)
        assertEquals(0.1f, o.px, 0.001f)
        assertEquals(0.9f, o.py, 0.001f)
        // Released: the point stays where the finger lifted.
        t.up(1)
        o = t.output(16)
        assertTrue(!o.pointerDown)
        assertEquals(0.1f, o.px, 0.001f)
        // A button is still a button.
        val cross = t.control("✕")
        t.down(2, cross.cx, cross.cy, 20)
        assertTrue(!t.output(20).pointerDown)
    }

    @Test
    fun trackpadMovesByTheFingerTapClicksLongPressClicksTwo() {
        val t = fps().apply {
            height = h
            config = config.copy(pointer = true, trackpad = true)
        }
        val (x, y) = freeRight
        // Touching down doesn't move the point; sliding moves it 1:1 across the screen.
        t.down(1, x, y, 0)
        assertEquals(0.5f, t.output(0).px, 0.001f)
        t.move(1, x + w * 0.1f, y, 20)
        t.move(1, x + w * 0.1f, y + h * 0.1f, 40)
        var o = t.output(40)
        assertEquals(0.6f, o.px, 0.001f)
        assertEquals(0.6f, o.py, 0.001f)
        // Moved: lifting leaves the point there and doesn't click.
        t.up(1, 60)
        o = t.output(70)
        assertFalse(o.tap)
        assertEquals(0.6f, o.px, 0.001f)
        // A tap clicks at the point, which stays put (not where the finger is).
        t.down(2, x, y, 1000)
        assertFalse(t.output(1050).tap)
        t.up(2, 1100)
        o = t.output(1110)
        assertTrue(o.tap)
        assertEquals(0.6f, o.px, 0.001f)
        assertTrue(t.needsTick())
        assertFalse(t.output(1100 + TouchTracker.CLICK_MS).tap)
        assertFalse(t.needsTick())
        // Held still: the second click, once, and no click on lifting.
        t.down(3, x, y, 2000)
        assertFalse(t.output(2000 + TouchTracker.LONG_MS - 1).longTap)
        assertTrue(t.output(2000 + TouchTracker.LONG_MS).longTap)
        assertFalse(t.output(2000 + TouchTracker.LONG_MS + TouchTracker.CLICK_MS).longTap)
        t.up(3, 2700)
        assertFalse(t.output(2710).tap)
        // A controller's stick moved it: the trackpad goes on from there.
        t.pointAt(0.2f, 0.3f)
        assertEquals(0.2f, t.output(3000).px, 0.001f)
    }

    @Test
    fun zonaMortaEInverter() {
        val t = fps(aim = AimPrefs(antiDeadzone = 0.2f, invertY = true))
        val (x, y) = freeRight
        t.down(1, x, y, 0)
        var py = y
        for (k in 1..10) {
            py += 0.05f * dp * 4
            t.move(1, x, py, k * 4L)
        }
        // Slowly down (0.05): gets past the dead zone (0.2 + 0.8 × 0.05) and, inverted, becomes up.
        assertEquals(-0.24f, t.output(40).ry, 0.01f)
    }

    @Test
    fun mirarDesligadoOuSemAnalogicoDireito() {
        val (x, y) = freeRight
        val off = fps(aim = AimPrefs(look = false))
        off.down(1, x, y, 0)
        off.move(1, x + 100, y, 10)
        assertEquals(TouchTracker.Output(), off.output(10))
        // The SNES has no right stick: the free area does nothing.
        val snes = tracker("snes").apply { width = w }
        snes.down(1, x, y, 0)
        snes.move(1, x + 100, y, 10)
        assertEquals(TouchTracker.Output(), snes.output(10))
    }

    @Test
    fun analogicoEsquerdoEmQualquerLugarDaMetadeEsquerda() {
        val t = fps()
        // Top of the left half, far from the stick, the D-pad and the shoulders.
        val x = w * 0.3f
        val y = h * 0.45f
        assertEquals(emptyList<TouchLayout.Control>(), TouchLayout.buttonsAt(t.controls, x, y))
        t.down(1, x, y)
        val l = t.controls.first { it.kind == TouchLayout.Kind.STICK && it.stick == 1 }
        t.move(1, x, y - l.r * 0.8f)
        assertEquals(-1f, t.output().ly, 0.001f)
        assertEquals(x, t.activeSticks().single().ax, 0.001f)
        // Off: nothing.
        val off = fps(aim = AimPrefs(leftAnywhere = false))
        off.down(1, x, y)
        off.move(1, x, y - l.r * 0.8f)
        assertEquals(TouchTracker.Output(), off.output())
    }

    @Test
    fun turboApertaESolta() {
        val probe = tracker("ps2")
        val r2 = probe.control("R2")
        val t = fps(mapOf(TouchEdits.key(r2) to ControlMode(turbo = true)))
        t.down(1, r2.cx, r2.cy, 0)
        assertEquals(ICore.BUTTON_R2, t.output(0).bits)
        assertEquals(0, t.output(TouchTracker.TURBO_HALF_MS).bits)
        assertEquals(ICore.BUTTON_R2, t.output(2 * TouchTracker.TURBO_HALF_MS).bits)
        assertTrue(t.needsTick())
    }

    @Test
    fun travarAlternaACadaToque() {
        val l2 = tracker("ps2").control("L2")
        val t = fps(mapOf(TouchEdits.key(l2) to ControlMode(toggle = true)))
        t.down(1, l2.cx, l2.cy)
        t.up(1)
        assertEquals(ICore.BUTTON_L2, t.output().bits)
        // Stays locked with no finger at all, and releases on the next tap.
        t.clear()
        assertEquals(ICore.BUTTON_L2, t.output().bits)
        t.down(1, l2.cx, l2.cy)
        t.up(1)
        assertEquals(0, t.output().bits)
        // The View's release() unlocks.
        t.down(1, l2.cx, l2.cy)
        t.unlatch()
        assertEquals(0, t.output().bits)
    }

    @Test
    fun botaoComMirarApertaEMiraJunto() {
        val r1 = tracker("ps2").control("R1")
        val t = fps(mapOf(TouchEdits.key(r1) to ControlMode(aim = true)), AimPrefs(antiDeadzone = 0f))
        t.down(1, r1.cx, r1.cy, 0)
        var px = r1.cx
        for (k in 1..10) {
            px -= 0.5f * dp * 4
            t.move(1, px, r1.cy, k * 4L)
        }
        // Dragged off the button: stays pressed and aims to the left.
        val o = t.output(40)
        assertEquals(ICore.BUTTON_R1, o.bits)
        assertEquals(-0.5f, o.rx, 0.01f)
    }
}
