package com.anyconsole.shell.touch

import com.anyconsole.shell.touch.TouchLayout.Control
import kotlin.math.hypot

/**
 * O que cada dedo está fazendo no controle da tela. Sem Android: a View só
 * repassa os toques e desenha.
 *
 * Um dedo fica com o que pegou ao encostar:
 * - o direcional: continua nele mesmo se escorregar pra fora;
 * - um analógico: flutuante, o centro é onde o dedo encostou (como o
 *   "relative" do Dolphin e do PPSSPP), e o valor segue o dedo até soltar.
 *   Com [Config.leftAnywhere], a área livre da metade esquerda também vira o
 *   analógico esquerdo;
 * - a área livre da metade direita ([Config.look]): mira. O analógico direito
 *   segue a velocidade do dedo, como o mouse num jogo de tiro; dedo parado
 *   é analógico no centro;
 * - os botões: o dedo desliza de um botão pro outro, e entre dois vizinhos
 *   aperta os dois. Um botão com "mirar" ([ControlMode.aim]) fica apertado
 *   enquanto o dedo arrasta e mira junto (atirar e mirar com o mesmo dedo).
 *
 * Modos por botão ([ControlMode]): turbo aperta e solta sozinho enquanto o
 * dedo está nele; travar alterna a cada toque (segurar a mira sem dedo).
 *
 * Tempos em milissegundos, na base que vier (o `eventTime` do Android); os
 * testes podem omitir.
 */
class TouchTracker {

    /** Estado do controle da tela: bits do ICore e os dois analógicos (-1 a 1, Y pra baixo). */
    data class Output(
        val bits: Int = 0,
        val lx: Float = 0f,
        val ly: Float = 0f,
        val rx: Float = 0f,
        val ry: Float = 0f,
        /** Onde o dedo aponta (frações da área do controle, y pra baixo); vale com [pointerDown]. */
        val px: Float = 0.5f,
        val py: Float = 0.5f,
        val pointerDown: Boolean = false,
        /** Botões de ação apertados ([TouchLayout.ACTION_FAST] e [TouchLayout.ACTION_REWIND]). */
        val actions: Int = 0,
    )

    /** Ajustes do jogador (ver [TouchSettings]). */
    data class Config(
        /** Pixels por dp: a velocidade da mira é medida em dp. */
        val dp: Float = 1f,
        val look: Boolean = true,
        /** 1: um dedo a 1 dp/ms (passada rápida) é o analógico no fim. */
        val lookSensitivity: Float = 1f,
        /** Mínimo que a mira manda quando mexe, pra passar da zona morta do jogo ([AimCurve]). */
        val antiDeadzone: Float = 0.15f,
        /** A mira vertical vezes isto (jogo de tiro mira mais pros lados). */
        val verticalRatio: Float = 1f,
        /** Expoente da curva da mira ([AimCurve]): 1 reto, maior dá mais precisão devagar. */
        val curve: Float = 1f,
        val invertY: Boolean = false,
        val leftAnywhere: Boolean = true,
        /** Modos por controle ([TouchEdits.key]). */
        val modes: Map<String, ControlMode> = emptyMap(),
        /**
         * A área livre aponta em vez de mirar ou mover o analógico (Wii,
         * pistola): encostar atira, o ponto fica onde o dedo saiu.
         */
        val pointer: Boolean = false,
    )

    /** Um analógico em uso, pra desenhar: onde o dedo encostou e o valor. */
    data class ActiveStick(val control: Control, val ax: Float, val ay: Float, val vx: Float, val vy: Float)

    /** Mira de um dedo: última posição e a velocidade suavizada. */
    private class Look(var x: Float, var y: Float, var t: Long) {
        var vx = 0f
        var vy = 0f
    }

    private sealed interface Owner {
        data object Buttons : Owner
        data class Dpad(val control: Control) : Owner
        data class Stick(val control: Control, val ax: Float, val ay: Float) : Owner
        class Aim(val look: Look) : Owner
        /** Botões presos ao dedo (algum com "mirar"), que também mira. */
        class Held(val controls: List<Control>, val look: Look) : Owner
        data object Pointer : Owner
        data class Action(val control: Control) : Owner
        /** Dedo que já fez o que tinha que fazer ao encostar (travou um botão de ação). */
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

    /** Largura da tela: separa a metade do analógico esquerdo da metade da mira. 0 desliga as duas áreas. */
    var width = 0f

    /** Altura da tela (pra fração do ponteiro). */
    var height = 0f

    /** Último ponto apontado, em frações da tela. */
    private var pointX = 0.5f
    private var pointY = 0.5f

    private val fingers = LinkedHashMap<Int, Finger>()

    /** Botões travados ([ControlMode.toggle]) agora apertados. */
    private var latched: Set<Control> = emptySet()

    /** Botões de ação travados (acelerar ligado com um toque). */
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

    /** Dedo fora de tudo: analógico esquerdo, mira ou nada. */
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

    /** Velocidade do dedo em dp/ms vezes a sensibilidade, suavizada entre eventos. */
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

    /** Solta os dedos; os botões travados continuam travados. */
    fun clear() = fingers.clear()

    /** Destrava tudo. */
    fun unlatch() {
        latched = emptySet()
        latchedActions = emptySet()
    }

    /** Precisa de outra [output] sem evento novo: mira (o dedo pode ter parado) ou turbo. */
    fun needsTick(): Boolean = fingers.values.any { f ->
        when (f.owner) {
            is Owner.Aim, is Owner.Held -> true
            Owner.Buttons -> TouchLayout.buttonsAt(controls, f.x, f.y).any { mode(it).turbo }
            else -> false
        }
    }

    fun output(now: Long = 0L): Output {
        // Turbo: metade do ciclo apertado, metade solto.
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

    /** Os analógicos com dedo agora. */
    fun activeSticks(): List<ActiveStick> = fingers.values.mapNotNull { f ->
        val o = f.owner as? Owner.Stick ?: return@mapNotNull null
        val (vx, vy) = TouchLayout.stickValue(o.control, o.ax, o.ay, f.x, f.y)
        ActiveStick(o.control, o.ax, o.ay, vx, vy)
    }

    /** Os botões com dedo agora ou travados (pra acender, e pros botões C, que não têm bit). */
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
        /** Quanto da velocidade anterior fica a cada evento (o toque chega a 240 Hz e treme). */
        private const val SMOOTH = 0.5f
        /** Dedo da mira sem mexer por mais que isso: analógico no centro. */
        const val LOOK_IDLE_MS = 50L
        /** Turbo a ~12 Hz: 40 ms apertado, 40 ms solto. */
        const val TURBO_HALF_MS = 40L
    }
}
