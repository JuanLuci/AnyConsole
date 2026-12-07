package com.anyconsole.shell.touch

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.os.SystemClock
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import com.anyconsole.core.ICore
import kotlin.math.hypot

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

    /** Layout editado de um console numa orientação (ver [TouchSettings.edits]). */
    var editsFor: (console: String, portrait: Boolean) -> Map<String, ControlEdit> = { _, _ -> emptyMap() }

    /** Saiu da edição com "Pronto": guardar o layout desta orientação. */
    var onEditDone: (portrait: Boolean, edits: Map<String, ControlEdit>) -> Unit = { _, _ -> }

    /** Textos da barra de edição: diminuir, aumentar, grade, restaurar, pronto. */
    var editLabels = listOf("−", "+", "Grade", "Restaurar", "Pronto")

    /** Textos da segunda barra, a do controle escolhido: turbo, travar, mirar, esconder. */
    var modeLabels = listOf("Turbo", "Travar", "Mirar", "Esconder")

    /** Modos por controle de um console ([TouchSettings.modes]). */
    var modesFor: (console: String) -> Map<String, ControlMode> = { emptyMap() }

    /** Um modo mudou na edição: guardar já. */
    var onModesChange: (console: String, modes: Map<String, ControlMode>) -> Unit = { _, _ -> }

    /** Mira e analógicos ([TouchSettings.aim]). */
    var aim = AimPrefs()
        set(value) {
            field = value
            tracker.config = config()
        }

    /** Botões combinados de um console ([TouchSettings.extras]). */
    var extrasFor: (console: String) -> List<Int> = { emptyList() }

    /** Tamanho de todo o controle ([TouchSettings.size]). */
    var size = 1f
        set(value) {
            field = value
            relayout()
        }

    /** Botões de ação que valem com este core ([TouchLayout.ACTION_FAST] e [TouchLayout.ACTION_REWIND]). */
    var actions = 0
        set(value) {
            field = value
            relayout()
        }

    /** Some quando ninguém toca ([TouchSettings.fade]). */
    var fade = false
        set(value) {
            field = value
            lastTouch = SystemClock.uptimeMillis()
            invalidate()
        }

    /** A área livre aponta (Wii, pistola; [TouchSettings.pointer] do console). */
    var pointer = false
        set(value) {
            field = value
            tracker.config = config()
        }

    private fun config() = aim.config(dp, modes).copy(pointer = pointer)

    /** Modo de edição: arrastar move, a barra no alto muda o tamanho. */
    var editing = false
        private set

    /** Layout padrão (sem as mudanças) e as mudanças do usuário. */
    private var base: List<TouchLayout.Control> = emptyList()
    private var edits: Map<String, ControlEdit> = emptyMap()
    private var modes: Map<String, ControlMode> = emptyMap()
    private var selected: String? = null
    private var dragId = -1
    private var dragX = 0f
    private var dragY = 0f
    private var dragStart = ControlEdit()
    private val toolbar = ArrayList<RectF>()
    private val modeBar = ArrayList<RectF>()
    /** Arrastar na edição encaixa numa grade ([GRID_DP]). */
    private var grid = false
    private var lastTouch = 0L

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

    private val portrait get() = height > width

    /** Lê de novo layout, modos e combinados (mudaram fora daqui: importar, layout do jogo). */
    fun reload() = relayout()

    private fun relayout() {
        if (width == 0 || height == 0) return
        val w = width.toFloat()
        val h = height.toFloat()
        base = TouchLayout.layout(console, w, h, dp, size)
            .filter { it.kind != TouchLayout.Kind.ACTION || actions and it.action != 0 } +
            TouchLayout.extras(console, extrasFor(console), w, h, dp, size)
        edits = editsFor(console, portrait)
        modes = modesFor(console)
        tracker.config = config()
        applyEdits()
        update()
        // Botões novos (acelerar, combinados) aparecem já, sem esperar um toque.
        invalidate()
    }

    private fun hidden(c: TouchLayout.Control) = modes[TouchEdits.key(c)]?.hidden == true

    private fun applyEdits() {
        controls = TouchEdits.apply(base, edits, width.toFloat(), height.toFloat())
        tracker.controls = controls.filterNot(::hidden)
        tracker.width = width.toFloat()
        tracker.height = height.toFloat()
    }

    /** Liga ou desliga um modo do controle escolhido ([modeLabels], na mesma ordem). */
    private fun modeAction(i: Int) {
        val c = controls.firstOrNull { TouchEdits.key(it) == selected } ?: return
        val key = TouchEdits.key(c)
        if (i < 3 && !TouchEdits.hasButtonModes(c) && !(i == 1 && c.kind == TouchLayout.Kind.ACTION)) return
        val m = modes[key] ?: ControlMode()
        val next = when (i) {
            0 -> m.copy(turbo = !m.turbo)
            1 -> m.copy(toggle = !m.toggle, aim = false)
            2 -> m.copy(aim = !m.aim, toggle = false)
            else -> m.copy(hidden = !m.hidden)
        }
        modes = modes + (key to next)
        onModesChange(console, modes)
        tracker.config = config()
        applyEdits()
        invalidate()
    }

    /** Entra no modo de edição (o jogo deve estar pausado). */
    fun startEditing() {
        tracker.clear()
        update()
        editing = true
        selected = null
        dragId = -1
        invalidate()
    }

    /** Sai da edição guardando o layout. */
    fun finishEditing() {
        if (!editing) return
        editing = false
        selected = null
        dragId = -1
        onEditDone(portrait, edits)
        invalidate()
    }

    private fun editAction(i: Int) {
        val key = selected
        when (i) {
            0, 1 -> if (key != null) {
                val e = edits[key] ?: ControlEdit()
                val s = (e.scale + if (i == 0) -0.1f else 0.1f).coerceIn(TouchEdits.MIN_SCALE, TouchEdits.MAX_SCALE)
                edits = edits + (key to e.copy(scale = s))
            }
            2 -> grid = !grid
            3 -> edits = emptyMap()
            4 -> return finishEditing()
        }
        applyEdits()
        invalidate()
    }

    private fun onEditTouch(event: MotionEvent) {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                if (dragId != -1) return
                val i = event.actionIndex
                val x = event.getX(i)
                val y = event.getY(i)
                val tool = toolbar.indexOfFirst { it.contains(x, y) }
                if (tool >= 0) return editAction(tool)
                val mode = modeBar.indexOfFirst { it.contains(x, y) }
                if (mode >= 0) return modeAction(mode)
                val hit = controls.filter(TouchEdits::editable)
                    .minByOrNull { hypot(x - it.cx, y - it.cy) / it.r }
                    ?.takeIf { hypot(x - it.cx, y - it.cy) <= maxOf(it.r, 24 * dp) * 1.3f }
                selected = hit?.let(TouchEdits::key)
                if (hit != null) {
                    dragId = event.getPointerId(i)
                    dragX = x
                    dragY = y
                    dragStart = edits[selected] ?: ControlEdit()
                }
                invalidate()
            }
            MotionEvent.ACTION_MOVE -> {
                val key = selected ?: return
                val i = event.findPointerIndex(dragId).takeIf { it >= 0 } ?: return
                var dx = dragStart.dx + (event.getX(i) - dragX) / width
                var dy = dragStart.dy + (event.getY(i) - dragY) / height
                base.firstOrNull { TouchEdits.key(it) == key }?.takeIf { grid }?.let { b ->
                    // Encaixa o centro na grade da tela.
                    val step = GRID_DP * dp
                    dx = (Math.round((b.cx + dx * width) / step) * step - b.cx) / width
                    dy = (Math.round((b.cy + dy * height) / step) * step - b.cy) / height
                }
                edits = edits + (key to dragStart.copy(dx = dx, dy = dy))
                applyEdits()
                invalidate()
            }
            MotionEvent.ACTION_POINTER_UP -> if (event.getPointerId(event.actionIndex) == dragId) dragId = -1
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> dragId = -1
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (fade) {
            val wasHidden = faded()
            lastTouch = SystemClock.uptimeMillis()
            if (wasHidden) invalidate()
        }
        if (editing) {
            onEditTouch(event)
            return true
        }
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val i = event.actionIndex
                if (TouchLayout.menuAt(controls, event.getX(i), event.getY(i)) != null) {
                    // O dedo do menu não vira botão: o tracker nem fica sabendo dele.
                    buzz()
                    onMenu()
                    return true
                }
                tracker.down(event.getPointerId(i), event.getX(i), event.getY(i), event.eventTime)
            }
            MotionEvent.ACTION_MOVE -> for (i in 0 until event.pointerCount) {
                tracker.move(event.getPointerId(i), event.getX(i), event.getY(i), event.eventTime)
            }
            MotionEvent.ACTION_POINTER_UP -> tracker.up(event.getPointerId(event.actionIndex))
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> tracker.clear()
        }
        update()
        return true
    }

    /** Solta tudo, até os botões travados (a tela some ou o jogo pausa). */
    fun release() {
        tracker.clear()
        tracker.unlatch()
        update()
    }

    private var ticking = false

    /** Mira e turbo mudam sem evento de toque: recalcula a cada quadro da tela enquanto precisar. */
    private val tick = Runnable {
        ticking = false
        update()
    }

    private fun update() {
        val next = tracker.output(SystemClock.uptimeMillis())
        if (!ticking && tracker.needsTick()) {
            ticking = true
            postOnAnimation(tick)
        }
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

    /** Com [fade], ninguém tocou faz [FADE_MS]. */
    private fun faded() = fade && !editing && SystemClock.uptimeMillis() - lastTouch > FADE_MS

    private val fadeTick = Runnable { invalidate() }

    override fun onDraw(canvas: Canvas) {
        if (faded()) return
        if (fade && !editing) {
            removeCallbacks(fadeTick)
            postDelayed(fadeTick, FADE_MS - (SystemClock.uptimeMillis() - lastTouch) + 16)
        }
        if (editing && grid) drawGrid(canvas)
        val active = tracker.activeSticks()
        for (c in controls) {
            if (editing && c.kind == TouchLayout.Kind.MENU) continue
            val hide = hidden(c)
            if (hide && !editing) continue
            // Escondido, na edição: apagado, pra dar pra escolher e mostrar de novo.
            val layer = if (hide) canvas.saveLayerAlpha(null, 70) else -1
            drawControl(canvas, c, active)
            if (!hide) drawBadges(canvas, c)
            if (layer >= 0) canvas.restoreToCount(layer)
        }
        if (editing) drawEditing(canvas)
    }

    private fun drawGrid(canvas: Canvas) {
        val step = GRID_DP * dp
        val old = stroke.color
        stroke.color = 0x22FFFFFF
        var x = 0f
        while (x <= width) {
            canvas.drawLine(x, 0f, x, height.toFloat(), stroke)
            x += step
        }
        var y = 0f
        while (y <= height) {
            canvas.drawLine(0f, y, width.toFloat(), y, stroke)
            y += step
        }
        stroke.color = old
    }

    /** Marquinhas no canto do botão: T turbo, ● travar, ⌖ mirar. */
    private fun drawBadges(canvas: Canvas, c: TouchLayout.Control) {
        val m = modes[TouchEdits.key(c)] ?: return
        val badge = buildString {
            if (m.turbo) append('T')
            if (m.toggle) append('●')
            if (m.aim) append('⌖')
        }
        if (badge.isEmpty()) return
        val size = maxOf(10 * dp, (if (c.kind == TouchLayout.Kind.PILL) c.halfH else c.r) * 0.45f)
        text.textSize = size
        val x = c.cx + (if (c.kind == TouchLayout.Kind.PILL) c.r else c.r * 0.75f)
        val y = c.cy - (if (c.kind == TouchLayout.Kind.PILL) c.halfH else c.r * 0.75f)
        val old = text.color
        text.color = 0xFFFFC107.toInt()
        canvas.drawText(badge, x, y - (text.ascent() + text.descent()) / 2, text)
        text.color = old
    }

    private fun drawControl(canvas: Canvas, c: TouchLayout.Control, active: List<TouchTracker.ActiveStick>) {
        val on = c in pressedControls || (c.bits != 0 && state.bits and c.bits == c.bits)
        fill.color = if (on) 0x66FFFFFF else 0x26FFFFFF
        when (c.kind) {
            TouchLayout.Kind.DPAD -> drawDpad(canvas, c)
            TouchLayout.Kind.STICK -> drawStick(canvas, c, active.firstOrNull { it.control == c })
            TouchLayout.Kind.MENU -> drawMenu(canvas, c)
            TouchLayout.Kind.ROUND, TouchLayout.Kind.ACTION -> {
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

    private val highlight = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = 0xFFFFC107.toInt()
    }

    /** Contorno no controle escolhido e a barra de botões no alto. */
    private fun drawEditing(canvas: Canvas) {
        highlight.strokeWidth = 3 * dp
        controls.firstOrNull { TouchEdits.key(it) == selected }?.let { c ->
            if (c.kind == TouchLayout.Kind.PILL) {
                rect.set(c.cx - c.r, c.cy - c.halfH, c.cx + c.r, c.cy + c.halfH)
                rect.inset(-4 * dp, -4 * dp)
                canvas.drawRoundRect(rect, c.halfH + 4 * dp, c.halfH + 4 * dp, highlight)
            } else {
                canvas.drawCircle(c.cx, c.cy, c.r + 4 * dp, highlight)
            }
        }
        text.textSize = 15 * dp
        val pad = 14 * dp
        val h = 40 * dp
        val gap = 8 * dp
        val widths = editLabels.map { maxOf(text.measureText(it) + 2 * pad, h) }
        var x = (width - widths.sum() - gap * (widths.size - 1)) / 2
        val top = 12 * dp
        toolbar.clear()
        for ((i, label) in editLabels.withIndex()) {
            val r = RectF(x, top, x + widths[i], top + h)
            toolbar += r
            // Pronto (o último) e a grade ligada acesos.
            val lit = i == editLabels.lastIndex || (i == 2 && grid)
            fill.color = if (lit) 0xE6FFC107.toInt() else 0xCC202020.toInt()
            canvas.drawRoundRect(r, h / 2, h / 2, fill)
            canvas.drawRoundRect(r, h / 2, h / 2, stroke)
            val old = text.color
            if (lit) text.color = 0xFF000000.toInt()
            canvas.drawText(label, r.centerX(), r.centerY() - (text.ascent() + text.descent()) / 2, text)
            text.color = old
            x += widths[i] + gap
        }

        // Segunda barra: os modos do controle escolhido (acesos quando ligados).
        modeBar.clear()
        val c = controls.firstOrNull { TouchEdits.key(it) == selected } ?: return
        val m = modes[TouchEdits.key(c)] ?: ControlMode()
        val states = listOf(m.turbo, m.toggle, m.aim, m.hidden)
        val usable = when {
            TouchEdits.hasButtonModes(c) -> modeLabels.indices.toList()
            c.kind == TouchLayout.Kind.ACTION -> listOf(1, 3)
            else -> listOf(3)
        }
        val mw = usable.map { maxOf(text.measureText(modeLabels[it]) + 2 * pad, h) }
        x = (width - mw.sum() - gap * (mw.size - 1)) / 2
        val top2 = top + h + gap
        // Os índices de [modeBar] são os de [modeLabels]; o que não vale fica com retângulo vazio.
        repeat(modeLabels.size) { modeBar += RectF() }
        for ((k, i) in usable.withIndex()) {
            val r = RectF(x, top2, x + mw[k], top2 + h)
            modeBar[i] = r
            fill.color = if (states[i]) 0xE6FFC107.toInt() else 0xCC202020.toInt()
            canvas.drawRoundRect(r, h / 2, h / 2, fill)
            canvas.drawRoundRect(r, h / 2, h / 2, stroke)
            val old = text.color
            if (states[i]) text.color = 0xFF000000.toInt()
            canvas.drawText(modeLabels[i], r.centerX(), r.centerY() - (text.ascent() + text.descent()) / 2, text)
            text.color = old
            x += mw[k] + gap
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

    private companion object {
        /** Passo da grade da edição. */
        const val GRID_DP = 16f
        /** Sem toque por isso, com [fade], o controle some. */
        const val FADE_MS = 4000L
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
