// SPDX-License-Identifier: MIT
package com.anyconsole.core.testpattern

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.Surface

/**
 * Desenha a ~60 fps numa Surface que pertence ao processo do shell.
 * A Surface só é trocada/solta com [lock] seguro, nunca no meio de um frame.
 */
class TestPatternRenderer {

    @Volatile var romSize: Long = -1
    @Volatile var frame: Long = 0

    @Volatile private var buttons = 0
    @Volatile private var stickX = 0f
    @Volatile private var stickY = 0f
    @Volatile private var running = true

    private val lock = Any()
    private var surface: Surface? = null // protegido por lock
    private var thread: Thread? = null // protegido por lock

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

    fun setInput(buttons: Int, lx: Float, ly: Float) {
        this.buttons = buttons
        stickX = lx
        stickY = ly
    }

    fun quit() {
        running = false
        val t = synchronized(lock) {
            surface?.release()
            surface = null
            thread
        }
        t?.join(500)
    }

    private fun loop() {
        while (running) {
            val start = System.nanoTime()
            val drew = synchronized(lock) {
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
                        // Surface abandonada pelo shell; espera a próxima.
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

    private fun draw(c: Canvas) {
        val w = c.width.toFloat()
        val h = c.height.toFloat()
        val f = frame

        c.drawColor(Color.HSVToColor(floatArrayOf((f % 360).toFloat(), 0.5f, 0.25f)))

        // Barras de cor no topo.
        val barW = w / BARS.size
        BARS.forEachIndexed { i, color ->
            fill.color = color
            c.drawRect(i * barW, 0f, (i + 1) * barW, h * 0.25f, fill)
        }

        // Linha varrendo a tela: se ela engasgar, tem frame perdido.
        val x = (f % 120) / 120f * w
        fill.color = Color.WHITE
        c.drawRect(x, 0f, x + 4f, h, fill)

        // Informações.
        text.textSize = h / 18f
        val line = text.textSize * 1.4f
        var y = h * 0.25f + line
        c.drawText("AnyConsole test core", 32f, y, text)
        y += line
        c.drawText("frame $f   ${w.toInt()}x${h.toInt()}", 32f, y, text)
        y += line
        c.drawText(if (romSize >= 0) "ROM: $romSize bytes" else "ROM: -", 32f, y, text)

        // Analógico.
        val r = h * 0.15f
        val cx = w - r - 48f
        val cy = h * 0.6f
        c.drawCircle(cx, cy, r, stroke)
        fill.color = Color.WHITE
        c.drawCircle(cx + stickX * r, cy + stickY * r, r * 0.2f, fill)

        // 16 botões: aceso = pressionado (ordem dos bits BUTTON_*).
        val b = buttons
        val box = h / 20f
        val top = h - box - 32f
        for (i in 0 until 16) {
            fill.color = if ((b and (1 shl i)) != 0) Color.GREEN else Color.DKGRAY
            val bx = 32f + i * (box + 8f)
            c.drawRect(bx, top, bx + box, top + box, fill)
        }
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
