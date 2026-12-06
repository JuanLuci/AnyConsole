package com.anyconsole.shell.touch

import com.anyconsole.core.ICore
import kotlin.math.hypot

/**
 * Onde fica cada botão do controle na tela e o que ele aperta. Sem Android:
 * dá pra testar no PC.
 *
 * Os bits são os do [ICore], que é posicional (layout Xbox): [ICore.BUTTON_A]
 * é o botão de baixo, [ICore.BUTTON_B] o da direita, [ICore.BUTTON_X] o da
 * esquerda e [ICore.BUTTON_Y] o de cima. Num core libretro isso vira B, A, Y e
 * X do RetroPad. Por isso o "A" de um NES (botão da direita) manda
 * [ICore.BUTTON_B].
 */
object TouchLayout {

    enum class Kind { DPAD, ROUND, PILL }

    /** `r`: raio (DPAD e ROUND) ou meia largura (PILL); `halfH`: meia altura da PILL. */
    data class Control(
        val kind: Kind,
        val cx: Float,
        val cy: Float,
        val r: Float,
        val halfH: Float,
        val bits: Int,
        val label: String,
    )

    private data class Face(val label: String, val bits: Int)

    /** Botões de ação de cada console, na ordem da esquerda pra direita (ou do losango: cima, esquerda, baixo, direita). */
    private fun faceButtons(console: String): List<Face> = when (console) {
        "a2600" -> listOf(Face("●", ICore.BUTTON_A))
        "nes", "gb", "gbc", "gba" -> listOf(Face("B", ICore.BUTTON_A), Face("A", ICore.BUTTON_B))
        "sms", "gg" -> listOf(Face("1", ICore.BUTTON_A), Face("2", ICore.BUTTON_B))
        "pce" -> listOf(Face("II", ICore.BUTTON_A), Face("I", ICore.BUTTON_B))
        // BlastEm: A, B e C do Mega Drive são B, A e R do RetroPad.
        "md" -> listOf(Face("A", ICore.BUTTON_A), Face("B", ICore.BUTTON_B), Face("C", ICore.BUTTON_R1))
        "ps1", "psx", "ps2", "psp" -> listOf(
            Face("△", ICore.BUTTON_Y), Face("□", ICore.BUTTON_X), Face("✕", ICore.BUTTON_A), Face("○", ICore.BUTTON_B),
        )
        else -> listOf(Face("X", ICore.BUTTON_Y), Face("Y", ICore.BUTTON_X), Face("B", ICore.BUTTON_A), Face("A", ICore.BUTTON_B))
    }

    private fun shoulders(console: String): List<Face> = when (console) {
        "gba", "snes", "nds", "psp", "dos", "n64", "gc", "wii", "saturn", "dc" ->
            listOf(Face("L", ICore.BUTTON_L1), Face("R", ICore.BUTTON_R1))
        "ps1", "psx", "ps2" -> listOf(
            Face("L1", ICore.BUTTON_L1), Face("R1", ICore.BUTTON_R1), Face("L2", ICore.BUTTON_L2), Face("R2", ICore.BUTTON_R2),
        )
        else -> emptyList()
    }

    /** Console sem Select (o Start basta). */
    private fun hasSelect(console: String) = console !in setOf("sms", "gg", "md", "a2600", "n64", "gc", "saturn", "dc")

    /**
     * Controles pra uma tela de [w] x [h] pixels, com [dp] pixels por dp.
     * Em retrato o controle fica na metade de baixo; em paisagem, nos cantos.
     */
    fun layout(console: String, w: Float, h: Float, dp: Float): List<Control> {
        val out = ArrayList<Control>()
        // Tamanho base limitado pela altura, pra caber em tela baixa.
        val unit = minOf(dp, h / 360f)
        val margin = 20 * unit
        val dpadR = 64 * unit
        val btnR = 28 * unit

        val dpadCx = margin + dpadR
        val dpadCy = h - margin - dpadR - 8 * unit
        out += Control(Kind.DPAD, dpadCx, dpadCy, dpadR, 0f, 0, "")

        // Botões de ação: o centro do grupo espelha o direcional.
        val faceCx = w - margin - dpadR
        val faceCy = dpadCy
        val face = faceButtons(console)
        val gap = btnR * 1.9f
        when (face.size) {
            1 -> out += round(face[0], faceCx, faceCy, btnR * 1.3f)
            2 -> {
                out += round(face[0], faceCx - gap * 0.75f, faceCy + gap * 0.35f, btnR)
                out += round(face[1], faceCx + gap * 0.75f, faceCy - gap * 0.35f, btnR)
            }
            3 -> {
                out += round(face[0], faceCx - gap * 1.05f, faceCy + gap * 0.4f, btnR)
                out += round(face[1], faceCx, faceCy, btnR)
                out += round(face[2], faceCx + gap * 1.05f, faceCy - gap * 0.4f, btnR)
            }
            else -> {
                out += round(face[0], faceCx, faceCy - gap, btnR)
                out += round(face[1], faceCx - gap, faceCy, btnR)
                out += round(face[2], faceCx, faceCy + gap, btnR)
                out += round(face[3], faceCx + gap, faceCy, btnR)
            }
        }

        // Ombros: L e R nos cantos de cima do grupo de cada lado.
        val sh = shoulders(console)
        val pillW = 34 * unit
        val pillH = 16 * unit
        val shY = dpadCy - dpadR - 40 * unit
        if (sh.size >= 2) {
            out += pill(sh[0], margin + pillW, shY, pillW, pillH)
            out += pill(sh[1], w - margin - pillW, shY, pillW, pillH)
        }
        if (sh.size >= 4) {
            out += pill(sh[2], margin + pillW, shY - 2.6f * pillH, pillW, pillH)
            out += pill(sh[3], w - margin - pillW, shY - 2.6f * pillH, pillW, pillH)
        }

        // Select e Start no meio, embaixo; em retrato não cabem entre os dois
        // grupos e sobem pra linha dos ombros.
        val midY = if (h > w) shY else h - margin - pillH
        val startW = 30 * unit
        if (hasSelect(console)) {
            out += pill(Face("SELECT", ICore.BUTTON_SELECT), w / 2 - startW * 1.25f, midY, startW, pillH * 0.8f)
            out += pill(Face("START", ICore.BUTTON_START), w / 2 + startW * 1.25f, midY, startW, pillH * 0.8f)
        } else {
            out += pill(Face("START", ICore.BUTTON_START), w / 2, midY, startW, pillH * 0.8f)
        }
        return out
    }

    private fun round(f: Face, cx: Float, cy: Float, r: Float) = Control(Kind.ROUND, cx, cy, r, 0f, f.bits, f.label)

    private fun pill(f: Face, cx: Float, cy: Float, halfW: Float, halfH: Float) =
        Control(Kind.PILL, cx, cy, halfW, halfH, f.bits, f.label)

    /**
     * Bits do direcional pra um toque em ([x], [y]): 8 direções, com uma
     * folga no centro. [anywhere]: o dedo começou no direcional, então vale
     * mesmo se escorregou pra fora dele.
     */
    fun dpadBits(c: Control, x: Float, y: Float, anywhere: Boolean): Int {
        val dx = x - c.cx
        val dy = y - c.cy
        val dist = hypot(dx, dy)
        if (dist < c.r * 0.2f) return 0
        if (!anywhere && dist > c.r * 1.3f) return 0
        // sen(22,5°): fora dessa faixa em torno do eixo, a diagonal aperta os dois.
        val t = 0.38f * dist
        var bits = 0
        if (dx > t) bits = bits or ICore.BUTTON_RIGHT
        if (dx < -t) bits = bits or ICore.BUTTON_LEFT
        if (dy > t) bits = bits or ICore.BUTTON_DOWN
        if (dy < -t) bits = bits or ICore.BUTTON_UP
        return bits
    }

    /** O controle (fora o direcional) sob ([x], [y]), com uma margem pra dedo gordo. */
    fun buttonAt(controls: List<Control>, x: Float, y: Float): Control? = controls.firstOrNull { c ->
        when (c.kind) {
            Kind.DPAD -> false
            Kind.ROUND -> hypot(x - c.cx, y - c.cy) <= c.r * 1.2f
            Kind.PILL -> kotlin.math.abs(x - c.cx) <= c.r * 1.15f && kotlin.math.abs(y - c.cy) <= c.halfH * 1.6f
        }
    }

    fun dpadOf(controls: List<Control>): Control? = controls.firstOrNull { it.kind == Kind.DPAD }

    fun isOnDpad(c: Control, x: Float, y: Float) = hypot(x - c.cx, y - c.cy) <= c.r * 1.3f
}
