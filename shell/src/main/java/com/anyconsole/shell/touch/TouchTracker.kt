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
 *   "relative" do Dolphin e do PPSSPP), e o valor segue o dedo até soltar;
 * - os botões: o dedo desliza de um botão pro outro, e entre dois vizinhos
 *   aperta os dois.
 */
class TouchTracker {

    /** Estado do controle da tela: bits do ICore e os dois analógicos (-1 a 1, Y pra baixo). */
    data class Output(
        val bits: Int = 0,
        val lx: Float = 0f,
        val ly: Float = 0f,
        val rx: Float = 0f,
        val ry: Float = 0f,
    )

    /** Um analógico em uso, pra desenhar: onde o dedo encostou e o valor. */
    data class ActiveStick(val control: Control, val ax: Float, val ay: Float, val vx: Float, val vy: Float)

    private sealed interface Owner {
        data object Buttons : Owner
        data class Dpad(val control: Control) : Owner
        data class Stick(val control: Control, val ax: Float, val ay: Float) : Owner
    }

    private class Finger(val owner: Owner, var x: Float, var y: Float)

    var controls: List<Control> = emptyList()
        set(value) {
            field = value
            fingers.clear()
        }

    private val fingers = LinkedHashMap<Int, Finger>()

    fun down(id: Int, x: Float, y: Float) {
        val dpad = TouchLayout.dpadOf(controls)
        val owner = when {
            dpad != null && TouchLayout.isOnDpad(dpad, x, y) -> Owner.Dpad(dpad)
            TouchLayout.buttonsAt(controls, x, y).isNotEmpty() -> Owner.Buttons
            else -> TouchLayout.stickAt(controls, x, y)?.let { Owner.Stick(it, x, y) } ?: Owner.Buttons
        }
        fingers[id] = Finger(owner, x, y)
    }

    fun move(id: Int, x: Float, y: Float) {
        fingers[id]?.let {
            it.x = x
            it.y = y
        }
    }

    fun up(id: Int) {
        fingers.remove(id)
    }

    fun clear() = fingers.clear()

    fun output(): Output {
        var bits = 0
        var lx = 0f
        var ly = 0f
        var rx = 0f
        var ry = 0f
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
                Owner.Buttons -> for (c in TouchLayout.buttonsAt(controls, f.x, f.y)) {
                    bits = bits or c.bits
                    rx += c.pushX
                    ry += c.pushY
                }
            }
        }
        return Output(bits, clampLen(lx, ly).first, clampLen(lx, ly).second, clampLen(rx, ry).first, clampLen(rx, ry).second)
    }

    /** Os analógicos com dedo agora. */
    fun activeSticks(): List<ActiveStick> = fingers.values.mapNotNull { f ->
        val o = f.owner as? Owner.Stick ?: return@mapNotNull null
        val (vx, vy) = TouchLayout.stickValue(o.control, o.ax, o.ay, f.x, f.y)
        ActiveStick(o.control, o.ax, o.ay, vx, vy)
    }

    /** Os botões com dedo agora (pros botões C, que não têm bit). */
    fun pressedControls(): Set<Control> = fingers.values
        .filter { it.owner == Owner.Buttons }
        .flatMap { TouchLayout.buttonsAt(controls, it.x, it.y) }
        .toSet()

    private fun clampLen(x: Float, y: Float): Pair<Float, Float> {
        val len = hypot(x, y)
        return if (len > 1f) (x / len) to (y / len) else x to y
    }
}
