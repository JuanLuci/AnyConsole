package com.anyconsole.shell.touch

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import com.anyconsole.core.ICore

/**
 * Controle na tela, por cima do jogo. Multitoque: cada dedo fica com o que
 * pegou ao encostar (ver [TouchTracker]). A cada mudança chama [onChange] com
 * os bits do [ICore] apertados e os dois analógicos.
 */
class TouchControlsView(context: Context) : View(context) {

    var console: String = ""
        set(value) {
            field = value
            relayout()
        }

    var onChange: (TouchTracker.Output) -> Unit = {}

    /** O botão de menu foi tocado. */
    var onMenu: () -> Unit = {}

    /** Vibrar ao apertar (ver [TouchSettings]). */
    var haptics = true

    private fun buzz() {
        if (haptics) performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
    }

    private var controls: List<TouchLayout.Control> = emptyList()
    private val tracker = TouchTracker()
    private var state = TouchTracker.Output()
    private var pressedControls: Set<TouchLayout.Control> = emptySet()

    private val dp = resources.displayMetrics.density
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1.5f * dp
        color = 0x66FFFFFF
    }
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = 0xCCFFFFFF.toInt()
        textAlign = Paint.Align.CENTER
        isFakeBoldText = true
    }
    private val arrow = Path()
    private val rect = RectF()

    init {
        // O jogo fica embaixo e aparece por trás.
        setWillNotDraw(false)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) = relayout()

    private fun relayout() {
        if (width == 0 || height == 0) return
        controls = TouchLayout.layout(console, width.toFloat(), height.toFloat(), dp)
        tracker.controls = controls
        update()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val i = event.actionIndex
                if (TouchLayout.menuAt(controls, event.getX(i), event.getY(i)) != null) {
                    // O dedo do menu não vira botão: o tracker nem fica sabendo dele.
                    buzz()
                    onMenu()
                    return true
                }
                tracker.down(event.getPointerId(i), event.getX(i), event.getY(i))
            }
            MotionEvent.ACTION_MOVE -> for (i in 0 until event.pointerCount) {
                tracker.move(event.getPointerId(i), event.getX(i), event.getY(i))
            }
            MotionEvent.ACTION_POINTER_UP -> tracker.up(event.getPointerId(event.actionIndex))
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> tracker.clear()
        }
        update()
        return true
    }

    /** Solta tudo (a tela some ou o jogo pausa). */
    fun release() {
        tracker.clear()
        update()
    }

    private fun update() {
        val next = tracker.output()
        val nextPressed = tracker.pressedControls()
        val sticksMoving = tracker.activeSticks().isNotEmpty() || state.lx != 0f || state.ly != 0f || state.rx != 0f || state.ry != 0f
        if (next != state) {
            // Vibra só quando entra botão novo (ou botão C), não quando solta nem no analógico.
            val newBits = next.bits and state.bits.inv() != 0
            val newC = (nextPressed - pressedControls).any { it.bits == 0 }
            if (newBits || newC) buzz()
            state = next
            onChange(next)
        }
        if (nextPressed != pressedControls || sticksMoving) {
            pressedControls = nextPressed
            invalidate()
        }
    }

    override fun onDraw(canvas: Canvas) {
        val active = tracker.activeSticks()
        for (c in controls) {
            val on = c in pressedControls || (c.bits != 0 && state.bits and c.bits == c.bits)
            fill.color = if (on) 0x66FFFFFF else 0x26FFFFFF
            when (c.kind) {
                TouchLayout.Kind.DPAD -> drawDpad(canvas, c)
                TouchLayout.Kind.STICK -> drawStick(canvas, c, active.firstOrNull { it.control == c })
                TouchLayout.Kind.MENU -> drawMenu(canvas, c)
                TouchLayout.Kind.ROUND -> {
                    canvas.drawCircle(c.cx, c.cy, c.r, fill)
                    canvas.drawCircle(c.cx, c.cy, c.r, stroke)
                    text.textSize = c.r * (if (c.label.length > 1) 0.6f else 0.8f)
                    canvas.drawText(c.label, c.cx, c.cy - (text.ascent() + text.descent()) / 2, text)
                }
                TouchLayout.Kind.PILL -> {
                    rect.set(c.cx - c.r, c.cy - c.halfH, c.cx + c.r, c.cy + c.halfH)
                    canvas.drawRoundRect(rect, c.halfH, c.halfH, fill)
                    canvas.drawRoundRect(rect, c.halfH, c.halfH, stroke)
                    text.textSize = c.halfH * (if (c.label.length > 2) 0.85f else 1.1f)
                    canvas.drawText(c.label, c.cx, c.cy - (text.ascent() + text.descent()) / 2, text)
                }
            }
        }
    }

    /** Base e alavanca; com dedo, a base vai pra onde ele encostou. */
    private fun drawStick(canvas: Canvas, c: TouchLayout.Control, s: TouchTracker.ActiveStick?) {
        val bx = s?.ax ?: c.cx
        val by = s?.ay ?: c.cy
        fill.color = 0x1AFFFFFF
        canvas.drawCircle(bx, by, c.r, fill)
        canvas.drawCircle(bx, by, c.r, stroke)
        val travel = c.r * 0.8f
        val kx = bx + (s?.vx ?: 0f) * travel
        val ky = by + (s?.vy ?: 0f) * travel
        fill.color = if (s != null) 0x80FFFFFF.toInt() else 0x40FFFFFF
        canvas.drawCircle(kx, ky, c.r * 0.45f, fill)
        canvas.drawCircle(kx, ky, c.r * 0.45f, stroke)
        if (c.label.isNotEmpty()) {
            text.textSize = c.r * 0.35f
            canvas.drawText(c.label, kx, ky - (text.ascent() + text.descent()) / 2, text)
        }
    }

    /** Círculo com três traços (≡). */
    private fun drawMenu(canvas: Canvas, c: TouchLayout.Control) {
        fill.color = 0x26FFFFFF
        canvas.drawCircle(c.cx, c.cy, c.r, fill)
        canvas.drawCircle(c.cx, c.cy, c.r, stroke)
        fill.color = 0xB3FFFFFF.toInt()
        val half = c.r * 0.45f
        val t = c.r * 0.07f
        for (k in -1..1) {
            val y = c.cy + k * c.r * 0.3f
            rect.set(c.cx - half, y - t, c.cx + half, y + t)
            canvas.drawRoundRect(rect, t, t, fill)
        }
    }

    private fun drawDpad(canvas: Canvas, c: TouchLayout.Control) {
        fill.color = 0x1AFFFFFF
        canvas.drawCircle(c.cx, c.cy, c.r, fill)
        canvas.drawCircle(c.cx, c.cy, c.r, stroke)
        // Uma seta por direção, acesa quando apertada.
        val dirs = listOf(
            ICore.BUTTON_UP to (0f to -1f),
            ICore.BUTTON_DOWN to (0f to 1f),
            ICore.BUTTON_LEFT to (-1f to 0f),
            ICore.BUTTON_RIGHT to (1f to 0f),
        )
        for ((bit, d) in dirs) {
            val (ux, uy) = d
            val tipX = c.cx + ux * c.r * 0.82f
            val tipY = c.cy + uy * c.r * 0.82f
            val baseX = c.cx + ux * c.r * 0.45f
            val baseY = c.cy + uy * c.r * 0.45f
            val half = c.r * 0.22f
            arrow.reset()
            arrow.moveTo(tipX, tipY)
            arrow.lineTo(baseX + uy * half, baseY - ux * half)
            arrow.lineTo(baseX - uy * half, baseY + ux * half)
            arrow.close()
            fill.color = if (state.bits and bit != 0) 0xCCFFFFFF.toInt() else 0x66FFFFFF
            canvas.drawPath(arrow, fill)
        }
    }
}
