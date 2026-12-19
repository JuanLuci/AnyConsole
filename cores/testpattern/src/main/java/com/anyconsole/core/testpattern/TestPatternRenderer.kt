// SPDX-License-Identifier: MIT
package com.anyconsole.core.testpattern

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.Surface
import com.anyconsole.core.InputChannel

/**
 * Draws at ~60 fps on a Surface owned by the shell's process and reads the
 * input from shared memory once per frame, as an emulator would.
 *
 * Surface and input channel are only swapped while holding [lock], never in
 * the middle of a frame.
 */
class TestPatternRenderer {

    @Volatile var romSize: Long = -1
    @Volatile var frame: Long = 0

    @Volatile private var running = true

    private val lock = Any()
    private var surface: Surface? = null // guarded by lock
    private var input: InputChannel? = null // guarded by lock
    private var thread: Thread? = null // guarded by lock

    // Only the render thread touches anything from here down.
    private var buttons = 0
    private val axes = FloatArray(6)
    private var lastInputTimeNs = 0L
    private var lastLatencyUs = -1L
    private var worstLatencyUs = 0L

    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 4f
        color = Color.WHITE
    }
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }

    fun setSurface(newSurface: Surface?) {
        synchronized(lock) {
            surface?.release()
            surface = newSurface
            if (newSurface != null && thread == null && running) {
                thread = Thread(::loop, "testpattern-render").also { it.start() }
            }
        }
    }

    fun setInput(channel: InputChannel?) {
        synchronized(lock) {
            input?.close()
            input = channel
        }
    }

    fun quit() {
        running = false
        val t = synchronized(lock) {
            surface?.release()
            surface = null
            thread
        }
        t?.join(500)
        synchronized(lock) {
            input?.close()
            input = null
        }
    }

    private fun loop() {
        while (running) {
            val start = System.nanoTime()
            val drew = synchronized(lock) {
                pollInput()
                val s = surface
                if (s == null || !s.isValid) {
                    false
                } else {
                    try {
                        val canvas = s.lockHardwareCanvas()
                        try {
                            draw(canvas)
                        } finally {
                            s.unlockCanvasAndPost(canvas)
                        }
                        true
                    } catch (e: RuntimeException) {
                        // Surface abandoned by the shell; wait for the next one.
                        false
                    }
                }
            }
            if (drew) frame++
            val elapsedMs = (System.nanoTime() - start) / 1_000_000
            val target = if (drew) FRAME_MS else IDLE_MS
            if (elapsedMs < target) Thread.sleep(target - elapsedMs)
        }
    }

    /** Called while holding lock, once per frame. */
    private fun pollInput() {
        val ch = input ?: return
        if (!ch.poll(0)) return
        buttons = ch.buttons
        for (i in axes.indices) axes[i] = ch.axis(i)
        val t = ch.timeNs
        if (t != 0L && t != lastInputTimeNs) {
            // New event: how long between the shell writing it and the core seeing it.
            lastInputTimeNs = t
            lastLatencyUs = (InputChannel.nowNs() - t) / 1000
            if (lastLatencyUs > worstLatencyUs) worstLatencyUs = lastLatencyUs
        }
    }

    private fun draw(c: Canvas) {
        val w = c.width.toFloat()
        val h = c.height.toFloat()
        val f = frame

        c.drawColor(Color.HSVToColor(floatArrayOf((f % 360).toFloat(), 0.5f, 0.25f)))

        // Color bars at the top.
        val barW = w / BARS.size
        BARS.forEachIndexed { i, color ->
            fill.color = color
            c.drawRect(i * barW, 0f, (i + 1) * barW, h * 0.25f, fill)
        }

        // Line sweeping the screen: if it stutters, a frame was dropped.
        val x = (f % 120) / 120f * w
        fill.color = Color.WHITE
        c.drawRect(x, 0f, x + 4f, h, fill)

        // Info.
        text.textSize = h / 18f
        val line = text.textSize * 1.4f
        var y = h * 0.25f + line
        c.drawText("AnyConsole test core", 32f, y, text)
        y += line
        c.drawText("frame $f   ${w.toInt()}x${h.toInt()}", 32f, y, text)
        y += line
        c.drawText(if (romSize >= 0) "ROM: $romSize bytes" else "ROM: -", 32f, y, text)
        y += line
        c.drawText(inputLine(), 32f, y, text)

        // Analog sticks.
        val r = h * 0.15f
        drawStick(c, w - 3 * r - 96f, h * 0.6f, r, axes[InputChannel.AXIS_LX], axes[InputChannel.AXIS_LY])
        drawStick(c, w - r - 48f, h * 0.6f, r, axes[InputChannel.AXIS_RX], axes[InputChannel.AXIS_RY])

        // 16 buttons: lit = pressed (BUTTON_* bit order).
        val b = buttons
        val box = h / 20f
        val top = h - box - 32f
        for (i in 0 until 16) {
            fill.color = if ((b and (1 shl i)) != 0) Color.GREEN else Color.DKGRAY
            val bx = 32f + i * (box + 8f)
            c.drawRect(bx, top, bx + box, top + box, fill)
        }
    }

    private fun inputLine(): String = when {
        input == null -> "input: no channel"
        lastLatencyUs < 0 -> "input: shared memory, waiting for an event"
        else -> "input: shared memory, latency %.2f ms (worst %.2f ms)"
            .format(lastLatencyUs / 1000f, worstLatencyUs / 1000f)
    }

    private fun drawStick(c: Canvas, cx: Float, cy: Float, r: Float, sx: Float, sy: Float) {
        c.drawCircle(cx, cy, r, stroke)
        fill.color = Color.WHITE
        c.drawCircle(cx + sx * r, cy + sy * r, r * 0.2f, fill)
    }

    private companion object {
        const val FRAME_MS = 16L
        const val IDLE_MS = 50L
        val BARS = intArrayOf(
            Color.WHITE, Color.YELLOW, Color.CYAN, Color.GREEN,
            Color.MAGENTA, Color.RED, Color.BLUE, Color.BLACK,
        )
    }
}
