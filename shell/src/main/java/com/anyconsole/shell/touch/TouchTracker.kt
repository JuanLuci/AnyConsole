package com.anyconsole.shell.touch

import com.anyconsole.shell.touch.TouchLayout.Control
import kotlin.math.hypot

/**
 * What each finger is doing on the on-screen controller. No Android: the View
 * just forwards the touches and draws.
 *
 * A finger keeps what it grabbed on touch-down:
 * - the D-pad: stays on it even if it slides off;
 * - a stick: floating, the center is where the finger touched down (like
 *   Dolphin's and PPSSPP's "relative"), and the value follows the finger until release.
 *   With [Config.leftAnywhere], the free area of the left half also becomes the
 *   left stick;
 * - the free area of the right half ([Config.look]): aim. The right stick
 *   follows the finger's speed, like the mouse in a shooter; a still finger
 *   is the stick at center;
 * - the buttons: the finger slides from one button to another, and between two
 *   neighbors presses both. A button with "aim" ([ControlMode.aim]) stays pressed
 *   while the finger drags and aims along (shoot and aim with the same finger).
 *
 * Per-button modes ([ControlMode]): turbo presses and releases by itself while the
 * finger is on it; lock toggles on each tap (hold aim without a finger).
 *
 * Times in milliseconds, on whatever base comes in (Android's `eventTime`); the
 * tests may omit them.
 */
class TouchTracker {

    /** On-screen controller state: ICore bits and both sticks (-1 to 1, Y down). */
    data class Output(
        val bits: Int = 0,
        val lx: Float = 0f,
        val ly: Float = 0f,
        val rx: Float = 0f,
        val ry: Float = 0f,
        /** Where the finger points (fractions of the controller area, y down); valid with [pointerDown]. */
        val px: Float = 0.5f,
        val py: Float = 0.5f,
        val pointerDown: Boolean = false,
        /** Pressed action buttons ([TouchLayout.ACTION_FAST] and [TouchLayout.ACTION_REWIND]). */
        val actions: Int = 0,
    )

    /** Player settings (see [TouchSettings]). */
    data class Config(
        /** Pixels per dp: aim speed is measured in dp. */
        val dp: Float = 1f,
        val look: Boolean = true,
        /** 1: a finger at 1 dp/ms (a fast swipe) is the stick at full tilt. */
        val lookSensitivity: Float = 1f,
        /** Minimum the aim sends when it moves, to get past the game's dead zone ([AimCurve]). */
        val antiDeadzone: Float = 0.15f,
        /** Vertical aim times this (shooters aim more sideways). */
        val verticalRatio: Float = 1f,
        /** Aim curve exponent ([AimCurve]): 1 linear, higher gives more precision when slow. */
        val curve: Float = 1f,
        val invertY: Boolean = false,
        val leftAnywhere: Boolean = true,
        /** Per-control modes ([TouchEdits.key]). */
        val modes: Map<String, ControlMode> = emptyMap(),
        /**
         * The free area points instead of aiming or moving the stick (Wii,
         * light gun): touching fires, the point stays where the finger lifted.
         */
        val pointer: Boolean = false,
    )

    /** A stick in use, for drawing: where the finger touched down and the value. */
    data class ActiveStick(val control: Control, val ax: Float, val ay: Float, val vx: Float, val vy: Float)

    /** A finger's aim: last position and the smoothed speed. */
    private class Look(var x: Float, var y: Float, var t: Long) {
        var vx = 0f
        var vy = 0f
    }

    private sealed interface Owner {
        data object Buttons : Owner
        data class Dpad(val control: Control) : Owner
        data class Stick(val control: Control, val ax: Float, val ay: Float) : Owner
        class Aim(val look: Look) : Owner
        /** Buttons held by the finger (some with "aim"), which also aims. */
        class Held(val controls: List<Control>, val look: Look) : Owner
        data object Pointer : Owner
        data class Action(val control: Control) : Owner
        /** Finger that already did its job on touch-down (locked an action button). */
        data object Idle : Owner
    }

    private class Finger(val owner: Owner, var x: Float, var y: Float)

    var controls: List<Control> = emptyList()
        set(value) {
            field = value
            fingers.clear()
            latched = emptySet()
            latchedActions = emptySet()
        }

    var config = Config()

    /** Screen width: separates the left-stick half from the aim half. 0 turns both areas off. */
    var width = 0f

    /** Screen height (for the pointer fraction). */
    var height = 0f

    /** Last pointed spot, in screen fractions. */
    private var pointX = 0.5f
    private var pointY = 0.5f

    private val fingers = LinkedHashMap<Int, Finger>()

    /** Locked buttons ([ControlMode.toggle]) currently pressed. */
    private var latched: Set<Control> = emptySet()

    /** Locked action buttons (fast-forward turned on with one tap). */
    private var latchedActions: Set<Control> = emptySet()

    private fun mode(c: Control) = config.modes[TouchEdits.key(c)] ?: ControlMode()

    fun down(id: Int, x: Float, y: Float, t: Long = 0L) {
        TouchLayout.actionAt(controls, x, y)?.let { a ->
            if (mode(a).toggle) {
                latchedActions = if (a in latchedActions) latchedActions - a else latchedActions + a
                fingers[id] = Finger(Owner.Idle, x, y)
            } else {
                fingers[id] = Finger(Owner.Action(a), x, y)
            }
            return
        }
        val dpad = TouchLayout.dpadOf(controls)
        val hit = TouchLayout.buttonsAt(controls, x, y)
        val owner = when {
            dpad != null && TouchLayout.isOnDpad(dpad, x, y) -> Owner.Dpad(dpad)
            hit.isNotEmpty() -> {
                for (c in hit) if (mode(c).toggle) latched = if (c in latched) latched - c else latched + c
                val held = hit.filterNot { mode(it).toggle }
                if (held.any { mode(it).aim }) Owner.Held(held, Look(x, y, t)) else Owner.Buttons
            }
            else -> TouchLayout.stickAt(controls, x, y)?.let { Owner.Stick(it, x, y) } ?: freeArea(x, y, t)
        }
        fingers[id] = Finger(owner, x, y)
    }

    /** Finger outside everything: left stick, aim or nothing. */
    private fun freeArea(x: Float, y: Float, t: Long): Owner {
        if (width <= 0f) return Owner.Buttons
        if (config.pointer) {
            point(x, y)
            return Owner.Pointer
        }
        val sticks = controls.filter { it.kind == TouchLayout.Kind.STICK }
        return if (x < width / 2) {
            val left = sticks.firstOrNull { it.stick != 2 }
            if (config.leftAnywhere && left != null) Owner.Stick(left, x, y) else Owner.Buttons
        } else {
            if (config.look && sticks.any { it.stick == 2 }) Owner.Aim(Look(x, y, t)) else Owner.Buttons
        }
    }

    fun move(id: Int, x: Float, y: Float, t: Long = 0L) {
        val f = fingers[id] ?: return
        f.x = x
        f.y = y
        when (val o = f.owner) {
            is Owner.Aim -> track(o.look, x, y, t)
            is Owner.Held -> track(o.look, x, y, t)
            Owner.Pointer -> point(x, y)
            else -> Unit
        }
    }

    private fun point(x: Float, y: Float) {
        if (width > 0f) pointX = (x / width).coerceIn(0f, 1f)
        if (height > 0f) pointY = (y / height).coerceIn(0f, 1f)
    }

    /** Finger speed in dp/ms times the sensitivity, smoothed between events. */
    private fun track(l: Look, x: Float, y: Float, t: Long) {
        val dt = (t - l.t).coerceAtLeast(1L).toFloat()
        val k = config.lookSensitivity / (config.dp * dt)
        l.vx = l.vx * SMOOTH + (x - l.x) * k * (1 - SMOOTH)
        l.vy = l.vy * SMOOTH + (y - l.y) * k * config.verticalRatio * (1 - SMOOTH)
        l.x = x
        l.y = y
        l.t = t
    }

    fun up(id: Int) {
        fingers.remove(id)
    }

    /** Releases the fingers; locked buttons stay locked. */
    fun clear() = fingers.clear()

    /** Unlocks everything. */
    fun unlatch() {
        latched = emptySet()
        latchedActions = emptySet()
    }

    /** Needs another [output] without a new event: aim (the finger may have stopped) or turbo. */
    fun needsTick(): Boolean = fingers.values.any { f ->
        when (f.owner) {
            is Owner.Aim, is Owner.Held -> true
            Owner.Buttons -> TouchLayout.buttonsAt(controls, f.x, f.y).any { mode(it).turbo }
            else -> false
        }
    }

    fun output(now: Long = 0L): Output {
        // Turbo: half the cycle pressed, half released.
        val turboOn = (now / TURBO_HALF_MS) % 2 == 0L
        var bits = 0
        var lx = 0f
        var ly = 0f
        var rx = 0f
        var ry = 0f
        fun press(c: Control) {
            if (mode(c).turbo && !turboOn) return
            bits = bits or c.bits
            rx += c.pushX
            ry += c.pushY
        }
        fun aim(l: Look) {
            if (now - l.t > LOOK_IDLE_MS) return
            val (ax, ay) = AimCurve.shape(l.vx, l.vy, config.antiDeadzone, config.curve)
            rx += ax
            ry += if (config.invertY) -ay else ay
        }
        var actions = 0
        for (c in latched) press(c)
        for (a in latchedActions) actions = actions or a.action
        for (f in fingers.values) {
            when (val o = f.owner) {
                is Owner.Dpad -> bits = bits or TouchLayout.dpadBits(o.control, f.x, f.y, anywhere = true)
                is Owner.Stick -> {
                    val (vx, vy) = TouchLayout.stickValue(o.control, o.ax, o.ay, f.x, f.y)
                    if (o.control.stick == 2) {
                        rx += vx
                        ry += vy
                    } else {
                        lx += vx
                        ly += vy
                    }
                }
                is Owner.Aim -> aim(o.look)
                is Owner.Held -> {
                    o.controls.forEach(::press)
                    aim(o.look)
                }
                Owner.Buttons -> for (c in TouchLayout.buttonsAt(controls, f.x, f.y)) if (!mode(c).toggle) press(c)
                Owner.Pointer -> Unit
                is Owner.Action -> actions = actions or o.control.action
                Owner.Idle -> Unit
            }
        }
        val l = clampLen(lx, ly)
        val r = clampLen(rx, ry)
        val down = fingers.values.any { it.owner == Owner.Pointer }
        return Output(bits, l.first, l.second, r.first, r.second, pointX, pointY, down, actions)
    }

    /** The sticks with a finger on them now. */
    fun activeSticks(): List<ActiveStick> = fingers.values.mapNotNull { f ->
        val o = f.owner as? Owner.Stick ?: return@mapNotNull null
        val (vx, vy) = TouchLayout.stickValue(o.control, o.ax, o.ay, f.x, f.y)
        ActiveStick(o.control, o.ax, o.ay, vx, vy)
    }

    /** The buttons with a finger on them now or locked (for lighting up, and for the C buttons, which have no bit). */
    fun pressedControls(): Set<Control> = latched + latchedActions + fingers.values.flatMap { f ->
        when (val o = f.owner) {
            Owner.Buttons -> TouchLayout.buttonsAt(controls, f.x, f.y).filterNot { mode(it).toggle }
            is Owner.Held -> o.controls
            is Owner.Action -> listOf(o.control)
            else -> emptyList()
        }
    }

    private fun clampLen(x: Float, y: Float): Pair<Float, Float> {
        val len = hypot(x, y)
        return if (len > 1f) (x / len) to (y / len) else x to y
    }

    companion object {
        /** How much of the previous speed is kept on each event (touch arrives at 240 Hz and jitters). */
        private const val SMOOTH = 0.5f
        /** Aim finger still for longer than this: stick at center. */
        const val LOOK_IDLE_MS = 50L
        /** Turbo at ~12 Hz: 40 ms pressed, 40 ms released. */
        const val TURBO_HALF_MS = 40L
    }
}
