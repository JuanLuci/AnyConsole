package com.anyconsole.shell.touch

import com.anyconsole.core.ICore
import kotlin.math.abs
import kotlin.math.hypot

/**
 * Onde fica cada controle na tela e o que ele aperta. Sem Android: dá pra
 * testar no PC.
 *
 * Os bits são os do [ICore], que é posicional (layout Xbox): [ICore.BUTTON_A]
 * é o botão de baixo, [ICore.BUTTON_B] o da direita, [ICore.BUTTON_X] o da
 * esquerda e [ICore.BUTTON_Y] o de cima. Num core libretro isso vira B, A, Y e
 * X do RetroPad. Por isso o "A" de um NES (botão da direita) manda
 * [ICore.BUTTON_B]. O rótulo de cada botão segue o mapeamento do core do
 * console (ver os comentários em [spec]).
 *
 * Ideias de outros emuladores livres: analógico flutuante (Dolphin, PPSSPP),
 * a área entre dois botões aperta os dois (o "ABXY diagonal" do RetroArch e
 * os botões compostos do Lemuroid), ombros nos cantos de cima em paisagem.
 */
object TouchLayout {

    /**
     * MENU: o botão que abre o menu do jogo (a View trata, não vira bit).
     * ACTION: acelerar ou voltar no tempo ([Control.action]), não vai pro jogo.
     */
    enum class Kind { DPAD, ROUND, PILL, STICK, MENU, ACTION }

    /**
     * Um controle. `r`: raio (DPAD, ROUND, STICK) ou meia largura (PILL);
     * `halfH`: meia altura da PILL. [group]: botões vizinhos do mesmo grupo
     * apertam juntos quando o dedo cai entre eles. [stick]: qual analógico um
     * STICK move (1 esquerdo, 2 direito). [pushX]/[pushY]: um botão que
     * empurra o analógico direito (os botões C do N64). [action]: o que um
     * ACTION faz ([ACTION_FAST], [ACTION_REWIND]).
     */
    data class Control(
        val kind: Kind,
        val cx: Float,
        val cy: Float,
        val r: Float,
        val halfH: Float = 0f,
        val bits: Int = 0,
        val label: String = "",
        val group: Int = 0,
        val stick: Int = 0,
        val pushX: Float = 0f,
        val pushY: Float = 0f,
        val action: Int = 0,
    )

    /** Acelerar enquanto segura. */
    const val ACTION_FAST = 1

    /** Voltar no tempo enquanto segura. */
    const val ACTION_REWIND = 2

    private data class Btn(val label: String, val bits: Int)

    private enum class Face { ONE, TWO, THREE, DIAMOND, SATURN, GAMECUBE, N64 }

    /**
     * O controle de um console. [face]: na ordem que [Face] espera (DIAMOND:
     * cima, esquerda, baixo, direita). [shoulders]: fileiras de ombros (esquerdo,
     * direito; null deixa o lado vazio), a primeira em cima. [sticks]:
     * quantos analógicos (0, 1 ou 2); com analógico o direcional fica menor,
     * em cima dele.
     */
    private data class Spec(
        val style: Face,
        val face: List<Btn>,
        val shoulders: List<Pair<Btn?, Btn?>> = emptyList(),
        val sticks: Int = 0,
        val select: Btn? = SELECT,
        val start: Btn = START,
        /** Gatilho perto do analógico (o Z do N64, que fica atrás do controle). */
        val nearStick: Btn? = null,
        val cButtons: Boolean = false,
        val rightStickLabel: String = "",
    )

    private val SELECT = Btn("SELECT", ICore.BUTTON_SELECT)
    private val START = Btn("START", ICore.BUTTON_START)

    private val NINTENDO = listOf(
        Btn("X", ICore.BUTTON_Y), Btn("Y", ICore.BUTTON_X), Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B),
    )
    private val PLAYSTATION = listOf(
        Btn("△", ICore.BUTTON_Y), Btn("□", ICore.BUTTON_X), Btn("✕", ICore.BUTTON_A), Btn("○", ICore.BUTTON_B),
    )
    private val L_R = listOf(Btn("L", ICore.BUTTON_L1) to Btn("R", ICore.BUTTON_R1))
    private val PS_SHOULDERS = listOf(
        Btn("L2", ICore.BUTTON_L2) to Btn("R2", ICore.BUTTON_R2),
        Btn("L1", ICore.BUTTON_L1) to Btn("R1", ICore.BUTTON_R1),
    )

    private fun spec(console: String): Spec = when (console) {
        // Stella: o botão do joystick é o B do RetroPad.
        "a2600" -> Spec(Face.ONE, listOf(Btn("●", ICore.BUTTON_A)), select = null)
        "nes", "gb", "gbc" -> Spec(Face.TWO, listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)))
        "gba" -> Spec(Face.TWO, listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)), L_R)
        "sms", "gg" -> Spec(Face.TWO, listOf(Btn("1", ICore.BUTTON_A), Btn("2", ICore.BUTTON_B)), select = null)
        "pce" -> Spec(Face.TWO, listOf(Btn("II", ICore.BUTTON_A), Btn("I", ICore.BUTTON_B)), start = Btn("RUN", ICore.BUTTON_START))
        // Beetle PC-FX: I e II são A e B do RetroPad, III e IV são X e Y, V e VI são L e R.
        "pcfx" -> Spec(
            Face.SATURN,
            listOf(
                Btn("III", ICore.BUTTON_Y), Btn("II", ICore.BUTTON_A), Btn("I", ICore.BUTTON_B),
                Btn("IV", ICore.BUTTON_X), Btn("V", ICore.BUTTON_L1), Btn("VI", ICore.BUTTON_R1),
            ),
            start = Btn("RUN", ICore.BUTTON_START),
        )
        // Beetle NGP: A e B são B e A do RetroPad; o Option é o Start.
        "ngp" -> Spec(
            Face.TWO,
            listOf(Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B)),
            select = null,
            start = Btn("OPTION", ICore.BUTTON_START),
        )
        // Beetle Cygne e Beetle VB: B e A são B e A do RetroPad.
        "ws" -> Spec(Face.TWO, listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)), select = null)
        "vb" -> Spec(Face.TWO, listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)), L_R)
        // Handy: B e A são B e A do RetroPad, Option 1 e 2 são L e R, o Start pausa.
        "lynx" -> Spec(
            Face.TWO,
            listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)),
            listOf(Btn("OPT 1", ICore.BUTTON_L1) to Btn("OPT 2", ICore.BUTTON_R1)),
            select = null,
            start = Btn("PAUSE", ICore.BUTTON_START),
        )
        // ProSystem: 1 e 2 são B e A do RetroPad; Select e Pause do console.
        "a7800" -> Spec(Face.TWO, listOf(Btn("1", ICore.BUTTON_A), Btn("2", ICore.BUTTON_B)), start = Btn("PAUSE", ICore.BUTTON_START))
        // Virtual Jaguar: C, B e A são Y, B e A do RetroPad; Pause e Option são Select e Start.
        "jaguar" -> Spec(
            Face.THREE,
            listOf(Btn("C", ICore.BUTTON_X), Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)),
            select = Btn("PAUSE", ICore.BUTTON_SELECT),
            start = Btn("OPTION", ICore.BUTTON_START),
        )
        // Gearcoleco: os botões amarelo (esquerdo) e vermelho (direito) são B e
        // A do RetroPad; as teclas 1 e 2 do teclado numérico são Y e X.
        "coleco" -> Spec(
            Face.DIAMOND,
            listOf(Btn("2", ICore.BUTTON_Y), Btn("1", ICore.BUTTON_X), Btn("L", ICore.BUTTON_A), Btn("R", ICore.BUTTON_B)),
            select = null,
        )
        // PokeMini: B e A são B e A do RetroPad, C é o R, o L sacode o console.
        "pokemini" -> Spec(
            Face.TWO,
            listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)),
            listOf(Btn("SHAKE", ICore.BUTTON_L1) to Btn("C", ICore.BUTTON_R1)),
            select = null,
        )
        // NeoCD: A, B, C e D são B, A, Y e X do RetroPad.
        "neocd" -> Spec(
            Face.DIAMOND,
            listOf(Btn("D", ICore.BUTTON_Y), Btn("C", ICore.BUTTON_X), Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B)),
        )
        // BlastEm: A, B e C do Mega Drive são B, A e R do RetroPad.
        "md" -> Spec(
            Face.THREE,
            listOf(Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B), Btn("C", ICore.BUTTON_R1)),
            select = null,
        )
        // ClownMDEmu (Mega CD): A, B e C são Y, B e A do RetroPad; X, Y e Z
        // são L, X e R; o Mode é o Select.
        "segacd" -> Spec(
            Face.SATURN,
            listOf(
                Btn("A", ICore.BUTTON_X), Btn("B", ICore.BUTTON_A), Btn("C", ICore.BUTTON_B),
                Btn("X", ICore.BUTTON_L1), Btn("Y", ICore.BUTTON_Y), Btn("Z", ICore.BUTTON_R1),
            ),
            select = Btn("MODE", ICore.BUTTON_SELECT),
        )
        "snes", "nds", "dos" -> Spec(Face.DIAMOND, NINTENDO, L_R)
        // PCSX ReARMed e SwanStation começam com o controle digital.
        "ps1", "psx" -> Spec(Face.DIAMOND, PLAYSTATION, PS_SHOULDERS)
        "psp" -> Spec(Face.DIAMOND, PLAYSTATION, L_R, sticks = 1)
        "ps2" -> Spec(Face.DIAMOND, PLAYSTATION, PS_SHOULDERS, sticks = 2)
        // Mupen64Plus-Next: A e B são B e Y do RetroPad, Z é o L2, L e R são
        // L e R, os botões C são o analógico direito.
        "n64" -> Spec(
            Face.N64,
            listOf(Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_X)),
            L_R,
            sticks = 1,
            select = null,
            nearStick = Btn("Z", ICore.BUTTON_L2),
            cButtons = true,
        )
        // Dolphin: A, B, X e Y do GameCube são os mesmos nomes do RetroPad; L
        // e R (analógicos) são L2 e R2, o Z é o R, o C-stick é o analógico direito.
        "gc" -> Spec(
            Face.GAMECUBE,
            listOf(Btn("A", ICore.BUTTON_B), Btn("B", ICore.BUTTON_A), Btn("X", ICore.BUTTON_Y), Btn("Y", ICore.BUTTON_X)),
            listOf(Btn("L", ICore.BUTTON_L2) to Btn("R", ICore.BUTTON_R2), null to Btn("Z", ICore.BUTTON_R1)),
            sticks = 2,
            select = null,
            rightStickLabel = "C",
        )
        // Dolphin, Classic Controller: L e R são L2 e R2, ZL e ZR são L e R.
        "wii" -> Spec(
            Face.DIAMOND,
            NINTENDO,
            listOf(
                Btn("L", ICore.BUTTON_L2) to Btn("R", ICore.BUTTON_R2),
                Btn("ZL", ICore.BUTTON_L1) to Btn("ZR", ICore.BUTTON_R1),
            ),
            sticks = 2,
            select = Btn("−", ICore.BUTTON_SELECT),
            start = Btn("+", ICore.BUTTON_START),
        )
        "switch" -> Spec(
            Face.DIAMOND,
            NINTENDO,
            listOf(
                Btn("L", ICore.BUTTON_L1) to Btn("R", ICore.BUTTON_R1),
                Btn("ZL", ICore.BUTTON_L2) to Btn("ZR", ICore.BUTTON_R2),
            ),
            sticks = 2,
            select = Btn("−", ICore.BUTTON_SELECT),
            start = Btn("+", ICore.BUTTON_START),
        )
        // Beetle Saturn: A, B e C são B, A e R do RetroPad; X, Y e Z são Y,
        // X e L; L e R são L2 e R2.
        "saturn" -> Spec(
            Face.SATURN,
            listOf(
                Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B), Btn("C", ICore.BUTTON_R1),
                Btn("X", ICore.BUTTON_X), Btn("Y", ICore.BUTTON_Y), Btn("Z", ICore.BUTTON_L1),
            ),
            listOf(Btn("L", ICore.BUTTON_L2) to Btn("R", ICore.BUTTON_R2)),
            select = null,
        )
        // Flycast: posição do Xbox (A embaixo, B direita, X esquerda, Y em
        // cima); os gatilhos L e R são L2 e R2.
        "dc" -> Spec(
            Face.DIAMOND,
            listOf(Btn("Y", ICore.BUTTON_Y), Btn("X", ICore.BUTTON_X), Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B)),
            listOf(Btn("L", ICore.BUTTON_L2) to Btn("R", ICore.BUTTON_R2)),
            sticks = 1,
            select = null,
        )
        else -> Spec(Face.DIAMOND, NINTENDO)
    }

    private const val FACE = 1
    private const val C_BUTTONS = 2

    /**
     * Controles pra uma tela de [w] x [h] pixels, com [dp] pixels por dp.
     * Em retrato o controle fica embaixo do jogo; em paisagem, nos cantos,
     * com os ombros em cima.
     */
    fun layout(console: String, w: Float, h: Float, dp: Float, size: Float = 1f): List<Control> {
        val s = spec(console)
        val out = ArrayList<Control>()
        val portrait = h > w
        // Tamanho base limitado pelo lado menor, pra caber em tela pequena; [size] é o do jogador.
        val u = minOf(dp, minOf(w, h) / 360f) * size
        val m = 20 * u
        val pillW = 34 * u
        val pillH = 16 * u

        // Esquerda: o controle principal (direcional ou analógico) embaixo.
        val mainR = if (s.sticks > 0) 58 * u else 64 * u
        val mainCx = m + 64 * u
        val mainCy = h - m - 64 * u - 8 * u
        val leftTop: Float
        if (s.sticks > 0) {
            out += Control(Kind.STICK, mainCx, mainCy, mainR, stick = 1)
            val r = 40 * u
            val cy = mainCy - mainR - 22 * u - r
            out += Control(Kind.DPAD, mainCx, cy, r)
            leftTop = cy - r
            // Z do N64: ao lado do analógico; em retrato não cabe ali (encosta nos
            // botões) e vai pra direita do direcional.
            s.nearStick?.let { b ->
                if (portrait) {
                    out += round(b, mainCx + r + 38 * u, cy, 26 * u, group = 0)
                } else {
                    out += round(b, mainCx + mainR + 48 * u, mainCy - mainR * 0.85f, 26 * u, group = 0)
                }
            }
        } else {
            out += Control(Kind.DPAD, mainCx, mainCy, mainR)
            leftTop = mainCy - mainR
        }

        // Direita: botões de ação embaixo, espelhando o controle principal.
        // Com poucos botões, maiores (Celeste no NES é pulo e dash o tempo todo).
        val btnR = when (s.style) {
            Face.ONE, Face.TWO -> 34 * u
            Face.THREE -> 31 * u
            else -> 28 * u
        }
        val gap = btnR * 1.9f
        // Centro dos botões: os grandes encostam na borda com a mesma folga.
        val fx = when (s.style) {
            Face.ONE -> w - m - 1.3f * btnR - 12 * u
            Face.TWO -> w - 8 * u - (0.75f * gap + btnR)
            Face.THREE -> w - 8 * u - (1.05f * gap + btnR)
            else -> w - m - 64 * u
        }
        val fy = mainCy
        var rightTop = fy - gap - btnR
        val f = s.face
        when (s.style) {
            Face.ONE -> out += round(f[0], fx, fy, btnR * 1.3f)
            Face.TWO -> {
                out += round(f[0], fx - gap * 0.75f, fy + gap * 0.35f, btnR)
                out += round(f[1], fx + gap * 0.75f, fy - gap * 0.35f, btnR)
            }
            Face.THREE -> {
                out += round(f[0], fx - gap * 1.05f, fy + gap * 0.4f, btnR)
                out += round(f[1], fx, fy, btnR)
                out += round(f[2], fx + gap * 1.05f, fy - gap * 0.4f, btnR)
            }
            Face.DIAMOND -> {
                out += round(f[0], fx, fy - gap, btnR)
                out += round(f[1], fx - gap, fy, btnR)
                out += round(f[2], fx, fy + gap, btnR)
                out += round(f[3], fx + gap, fy, btnR)
            }
            Face.SATURN -> {
                // Duas fileiras de três, a de cima um pouco deslocada, como no controle.
                val r = 24 * u
                val sx = fx - 18 * u
                val dx = 2.3f * r
                for (i in 0 until 3) {
                    out += round(f[i], sx + (i - 1) * dx, fy + 0.9f * r, r)
                    out += round(f[3 + i], sx + (i - 1) * dx + 0.4f * r, fy - 1.6f * r, r)
                }
                rightTop = fy - 2.6f * r
            }
            Face.GAMECUBE -> {
                // A grande no meio, B embaixo à esquerda, X à direita, Y em cima.
                out += round(f[0], fx, fy, 34 * u)
                out += round(f[1], fx - 54 * u, fy + 32 * u, 22 * u)
                out += round(f[2], fx + 54 * u, fy - 26 * u, 24 * u)
                out += round(f[3], fx - 18 * u, fy - 58 * u, 24 * u)
                rightTop = fy - 84 * u
            }
            Face.N64 -> {
                // B em cima à esquerda do A, como no controle.
                out += round(f[0], fx + 8 * u, fy + 20 * u, 34 * u)
                out += round(f[1], fx - 60 * u, fy - 20 * u, 30 * u)
                rightTop = fy - 50 * u
            }
        }

        // Botões C (N64): losango pequeno em cima dos botões de ação.
        if (s.cButtons) {
            val r = 20 * u
            val g = r * 1.9f
            val cx = fx + 4 * u
            val cy = rightTop - 18 * u - g - r
            out += cButton("C▲", cx, cy - g, r, 0f, -1f)
            out += cButton("C◀", cx - g, cy, r, -1f, 0f)
            out += cButton("C▼", cx, cy + g, r, 0f, 1f)
            out += cButton("C▶", cx + g, cy, r, 1f, 0f)
            rightTop = cy - g - r
        }

        // Analógico direito: em paisagem, embaixo entre o meio e os botões; em
        // retrato não cabe ali e sobe pra cima dos botões.
        var rightStickLeft = Float.MAX_VALUE
        if (s.sticks >= 2) {
            val r = 46 * u
            if (portrait) {
                val cy = rightTop - 22 * u - r
                out += Control(Kind.STICK, fx, cy, r, stick = 2, label = s.rightStickLabel)
                rightTop = cy - r
            } else {
                out += Control(Kind.STICK, fx - 154 * u, h - m - r, r, stick = 2, label = s.rightStickLabel)
                rightStickLeft = fx - 154 * u - r
            }
        }

        // Ombros: em paisagem nos cantos de cima; em retrato em cima de cada lado do controle.
        val rows = s.shoulders.size
        val rowGap = 2.6f * pillH
        val firstRowY = if (portrait) minOf(leftTop, rightTop) - 26 * u - pillH - (rows - 1).coerceAtLeast(0) * rowGap else m + pillH
        s.shoulders.forEachIndexed { row, (l, r) ->
            val y = firstRowY + row * rowGap
            if (l != null) out += pill(l, m + pillW, y, pillW, pillH)
            if (r != null) out += pill(r, w - m - pillW, y, pillW, pillH)
        }

        // Select e Start no meio: embaixo em paisagem; em retrato, na linha de cima
        // do controle. Em paisagem estreita, se o analógico direito chega no meio,
        // sobem pro alto, entre os ombros.
        val startW = 30 * u
        val pairRight = w / 2 + (if (s.select != null) startW * 2.25f else startW)
        val midY = when {
            portrait -> if (rows > 0) firstRowY else minOf(leftTop, rightTop) - 26 * u - pillH
            // (abaixo do botão de menu, que fica no alto do meio)
            pairRight + 8 * u > rightStickLeft -> m + 2 * MENU_R * u + 8 * u + pillH * 0.8f
            else -> h - m - pillH
        }
        // Menu do jogo: pequeno, no alto do meio (em cima do jogo, mas fora dos botões).
        out += Control(Kind.MENU, w / 2, m + MENU_R * u, MENU_R * u)
        // Voltar no tempo e acelerar dos lados do menu.
        out += Control(Kind.ACTION, w / 2 - 2.6f * MENU_R * u, m + MENU_R * u, MENU_R * u, label = "⏪", action = ACTION_REWIND)
        out += Control(Kind.ACTION, w / 2 + 2.6f * MENU_R * u, m + MENU_R * u, MENU_R * u, label = "⏩", action = ACTION_FAST)

        val sel = s.select
        if (sel != null) {
            out += pill(sel, w / 2 - startW * 1.25f, midY, startW, pillH * 0.8f)
            out += pill(s.start, w / 2 + startW * 1.25f, midY, startW, pillH * 0.8f)
        } else {
            out += pill(s.start, w / 2, midY, startW, pillH * 0.8f)
        }
        return out
    }

    /**
     * Botões combinados do jogador ([bits] cada um, vários botões de uma vez),
     * numa fileira no meio da altura, do lado direito; ele arrasta pra onde quiser.
     */
    fun extras(console: String, bits: List<Int>, w: Float, h: Float, dp: Float, size: Float = 1f): List<Control> {
        val u = minOf(dp, minOf(w, h) / 360f) * size
        val r = 24 * u
        return bits.mapIndexed { i, b ->
            Control(Kind.ROUND, w - 20 * u - r - i * 2.4f * r, h * 0.42f, r, bits = b, label = comboLabel(console, b))
        }
    }

    /** Os botões do console, com o nome que têm nele, pra montar um combinado. */
    fun buttons(console: String): List<Pair<String, Int>> {
        val s = spec(console)
        val out = LinkedHashMap<Int, String>()
        for (b in s.face) out.putIfAbsent(b.bits, b.label)
        for ((l, r) in s.shoulders) {
            l?.let { out.putIfAbsent(it.bits, it.label) }
            r?.let { out.putIfAbsent(it.bits, it.label) }
        }
        s.nearStick?.let { out.putIfAbsent(it.bits, it.label) }
        if (s.sticks >= 1) out.putIfAbsent(ICore.BUTTON_L3, "L3")
        if (s.sticks >= 2) out.putIfAbsent(ICore.BUTTON_R3, "R3")
        s.select?.let { out.putIfAbsent(it.bits, it.label) }
        out.putIfAbsent(s.start.bits, s.start.label)
        out.putIfAbsent(ICore.BUTTON_UP, "↑")
        out.putIfAbsent(ICore.BUTTON_DOWN, "↓")
        out.putIfAbsent(ICore.BUTTON_LEFT, "←")
        out.putIfAbsent(ICore.BUTTON_RIGHT, "→")
        return out.map { (bit, label) -> label to bit }
    }

    /** "A+B": os nomes dos botões de [bits] no console, na ordem de [buttons]. */
    fun comboLabel(console: String, bits: Int): String =
        buttons(console).filter { bits and it.second != 0 }.joinToString("+") { it.first }

    private fun round(b: Btn, cx: Float, cy: Float, r: Float, group: Int = FACE) =
        Control(Kind.ROUND, cx, cy, r, bits = b.bits, label = b.label, group = group)

    private fun cButton(label: String, cx: Float, cy: Float, r: Float, px: Float, py: Float) =
        Control(Kind.ROUND, cx, cy, r, label = label, group = C_BUTTONS, pushX = px, pushY = py)

    private fun pill(b: Btn, cx: Float, cy: Float, halfW: Float, halfH: Float) =
        Control(Kind.PILL, cx, cy, halfW, halfH, b.bits, b.label)

    /**
     * Bits do direcional pra um toque em ([x], [y]): 8 direções, com uma
     * folga no centro. [anywhere]: o dedo começou no direcional, então vale
     * mesmo se escorregou pra fora dele.
     */
    fun dpadBits(c: Control, x: Float, y: Float, anywhere: Boolean): Int {
        val dx = x - c.cx
        val dy = y - c.cy
        val dist = hypot(dx, dy)
        if (dist < c.r * 0.15f) return 0
        if (!anywhere && dist > DPAD_REACH * c.r) return 0
        // Diagonal mais larga que as retas (54° contra 36°): no dedo a diagonal
        // é o que mais escapa, e jogo de plataforma vive dela. sen(18°) = 0,31.
        val t = 0.31f * dist
        var bits = 0
        if (dx > t) bits = bits or ICore.BUTTON_RIGHT
        if (dx < -t) bits = bits or ICore.BUTTON_LEFT
        if (dy > t) bits = bits or ICore.BUTTON_DOWN
        if (dy < -t) bits = bits or ICore.BUTTON_UP
        return bits
    }

    /** Distância normalizada (1 = na borda) de ([x], [y]) a um botão; infinito pros que não são botão. */
    private fun reach(c: Control, x: Float, y: Float): Float = when (c.kind) {
        Kind.ROUND -> hypot(x - c.cx, y - c.cy) / c.r
        Kind.PILL -> maxOf(abs(x - c.cx) / c.r, abs(y - c.cy) / (c.halfH * 1.4f))
        else -> Float.POSITIVE_INFINITY
    }

    /**
     * Os botões apertados por um dedo em ([x], [y]). Entre dois botões
     * vizinhos do mesmo grupo (fora dos dois círculos, perto da linha que liga
     * os centros) aperta os dois; senão o mais perto, com uma margem pra dedo
     * gordo (70% do raio nos botões de ação, 20% nos outros, 15% na largura
     * das pílulas).
     */
    fun buttonsAt(controls: List<Control>, x: Float, y: Float): List<Control> {
        val rounds = controls.filter { it.kind == Kind.ROUND && it.group != 0 }
        for (i in rounds.indices) {
            for (j in i + 1 until rounds.size) {
                val a = rounds[i]
                val b = rounds[j]
                if (a.group != b.group) continue
                val r = minOf(a.r, b.r)
                val d = hypot(a.cx - b.cx, a.cy - b.cy)
                // Vizinhos: perto o bastante pra um dedo cobrir os dois.
                if (d > a.r + b.r + 1.4f * r) continue
                val da = hypot(x - a.cx, y - a.cy)
                val db = hypot(x - b.cx, y - b.cy)
                // Lente em volta do ponto entre as bordas: até 0,3 raio além
                // da metade do caminho de cada centro, fora dos dois círculos.
                val gapA = a.r + (d - a.r - b.r) / 2
                val gapB = b.r + (d - a.r - b.r) / 2
                if (da > a.r && db > b.r && da <= gapA + 0.3f * r && db <= gapB + 0.3f * r) return listOf(a, b)
            }
        }
        val best = controls.minByOrNull { reach(it, x, y) } ?: return emptyList()
        // Os botões de ação pegam bem além do desenho (o dedo não vê onde
        // encosta); os pequenos (C, Z, pílulas) só um pouco.
        val limit = when {
            best.kind == Kind.PILL -> 1.15f
            best.group == FACE -> 1.7f
            else -> 1.2f
        }
        return if (reach(best, x, y) <= limit) listOf(best) else emptyList()
    }

    fun dpadOf(controls: List<Control>): Control? = controls.firstOrNull { it.kind == Kind.DPAD }

    /** O botão de menu, se o dedo em ([x], [y]) pegou ele (com folga pro dedo). */
    fun menuAt(controls: List<Control>, x: Float, y: Float): Control? =
        controls.firstOrNull { it.kind == Kind.MENU && hypot(x - it.cx, y - it.cy) <= it.r * 1.4f }

    /** Acelerar ou voltar no tempo, se o dedo em ([x], [y]) pegou (com folga pro dedo). */
    fun actionAt(controls: List<Control>, x: Float, y: Float): Control? = controls
        .filter { it.kind == Kind.ACTION && hypot(x - it.cx, y - it.cy) <= it.r * 1.4f }
        .minByOrNull { hypot(x - it.cx, y - it.cy) }

    /** Raio do botão de menu, em dp. */
    private const val MENU_R = 18f

    fun isOnDpad(c: Control, x: Float, y: Float) = hypot(x - c.cx, y - c.cy) <= c.r * DPAD_REACH

    /** Até onde (em raios) um dedo que encosta pega o direcional. */
    private const val DPAD_REACH = 1.6f

    /**
     * O analógico que pega um dedo que encostou em ([x], [y]): a área dele vai
     * além do desenho (1,5 raio), porque o analógico é flutuante e o centro
     * passa a ser onde o dedo encostou.
     */
    fun stickAt(controls: List<Control>, x: Float, y: Float): Control? = controls
        .filter { it.kind == Kind.STICK && hypot(x - it.cx, y - it.cy) <= it.r * 1.5f }
        .minByOrNull { hypot(x - it.cx, y - it.cy) / it.r }

    /**
     * Posição do analógico pra um dedo que encostou em ([ax], [ay]) e está em
     * ([x], [y]): -1 a 1 em cada eixo (Y pra baixo, como o Android), dentro do
     * círculo de raio 1. O curso todo é 80% do raio do desenho.
     */
    fun stickValue(c: Control, ax: Float, ay: Float, x: Float, y: Float): Pair<Float, Float> {
        val travel = c.r * 0.8f
        var vx = (x - ax) / travel
        var vy = (y - ay) / travel
        val len = hypot(vx, vy)
        if (len > 1f) {
            vx /= len
            vy /= len
        }
        return vx to vy
    }
}
