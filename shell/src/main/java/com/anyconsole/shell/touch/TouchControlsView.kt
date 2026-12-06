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
 * Controle na tela, por cima do jogo. Multitoque: cada dedo aperta o que
 * estiver embaixo dele, e o dedo que começou no direcional continua nele
 * mesmo se escorregar pra fora. A cada mudança chama [onChange] com os bits
 * do [ICore] apertados agora.
 */
class TouchControlsView(context: Context) : View(context) {

    var console: String = ""
        set(value) {
            field = value
            relayout()
        }

    var onChange: (Int) -> Unit = {}

    private var controls: List<TouchLayout.Control> = emptyList()
    private var pressed = 0
    /** Dedos que começaram no direcional. */
    private val dpadPointers = HashSet<Int>()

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
        invalidate()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val dpad = TouchLayout.dpadOf(controls)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val i = event.actionIndex
                if (dpad != null && TouchLayout.isOnDpad(dpad, event.getX(i), event.getY(i))) {
                    dpadPointers += event.getPointerId(i)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> dpadPointers.clear()
            MotionEvent.ACTION_POINTER_UP -> dpadPointers -= event.getPointerId(event.actionIndex)
        }
        var bits = 0
        val lifting = event.actionMasked == MotionEvent.ACTION_POINTER_UP
        if (event.actionMasked != MotionEvent.ACTION_UP && event.actionMasked != MotionEvent.ACTION_CANCEL) {
            for (i in 0 until event.pointerCount) {
                if (lifting && i == event.actionIndex) continue
                val x = event.getX(i)
                val y = event.getY(i)
                val id = event.getPointerId(i)
                bits = bits or if (dpad != null && id in dpadPointers) {
                    TouchLayout.dpadBits(dpad, x, y, anywhere = true)
                } else {
                    TouchLayout.buttonAt(controls, x, y)?.bits ?: 0
                }
            }
        }
        if (bits != pressed) {
            // Vibra só quando entra botão novo, não quando solta.
            if (bits and pressed.inv() != 0) performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
            pressed = bits
            onChange(bits)
            invalidate()
        }
        return true
    }

    /** Solta tudo (a tela some ou o jogo pausa). */
    fun release() {
        dpadPointers.clear()
        if (pressed != 0) {
            pressed = 0
            onChange(0)
            invalidate()
        }
    }

    override fun onDraw(canvas: Canvas) {
        for (c in controls) {
            val on = c.bits != 0 && pressed and c.bits == c.bits
            fill.color = if (on) 0x66FFFFFF else 0x26FFFFFF
            when (c.kind) {
                TouchLayout.Kind.DPAD -> drawDpad(canvas, c)
                TouchLayout.Kind.ROUND -> {
                    canvas.drawCircle(c.cx, c.cy, c.r, fill)
                    canvas.drawCircle(c.cx, c.cy, c.r, stroke)
                    text.textSize = c.r * 0.8f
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
            fill.color = if (pressed and bit != 0) 0xCCFFFFFF.toInt() else 0x66FFFFFF
            canvas.drawPath(arrow, fill)
        }
    }
}
