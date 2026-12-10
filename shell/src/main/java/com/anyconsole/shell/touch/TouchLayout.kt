package com.anyconsole.shell.touch

import com.anyconsole.core.ICore
import kotlin.math.abs
import kotlin.math.hypot

/**
 * Where each control sits on the screen and what it presses. No Android: can be
 * tested on the PC.
 *
 * The bits are [ICore]'s, which is positional (Xbox layout): [ICore.BUTTON_A]
 * is the bottom button, [ICore.BUTTON_B] the right one, [ICore.BUTTON_X] the
 * left one and [ICore.BUTTON_Y] the top one. In a libretro core these become the
 * RetroPad's B, A, Y and X. That's why an NES "A" (the right button) sends
 * [ICore.BUTTON_B]. Each button's label follows the mapping of the console's
 * core (see the comments in [spec]).
 *
 * Ideas from other open-source emulators: floating stick (Dolphin, PPSSPP),
 * the area between two buttons presses both (RetroArch's "ABXY diagonal" and
 * Lemuroid's composite buttons), shoulders in the top corners in landscape.
 */
object TouchLayout {

    /**
     * MENU: the button that opens the game menu (the View handles it, it isn't a bit).
     * ACTION: fast-forward or rewind ([Control.action]), doesn't go to the game.
     */
    enum class Kind { DPAD, ROUND, PILL, STICK, MENU, ACTION }

    /**
     * A control. `r`: radius (DPAD, ROUND, STICK) or half width (PILL);
     * `halfH`: half height of the PILL. [group]: neighboring buttons of the same group
     * press together when the finger lands between them. [stick]: which stick a
     * STICK moves (1 left, 2 right). [pushX]/[pushY]: a button that
     * pushes the right stick (the N64 C buttons). [action]: what an
     * ACTION does ([ACTION_FAST], [ACTION_REWIND]).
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

    /** Fast-forward while held. */
    const val ACTION_FAST = 1

    /** Rewind while held. */
    const val ACTION_REWIND = 2

    private data class Btn(val label: String, val bits: Int)

    private enum class Face { ONE, TWO, THREE, DIAMOND, SATURN, GAMECUBE, N64 }

    /**
     * A console's controller. [face]: in the order [Face] expects (DIAMOND:
     * top, left, bottom, right). [shoulders]: rows of shoulders (left,
     * right; null leaves that side empty), the first one on top. [sticks]:
     * how many sticks (0, 1 or 2); with a stick the D-pad gets smaller,
     * above it.
     */
    private data class Spec(
        val style: Face,
        val face: List<Btn>,
        val shoulders: List<Pair<Btn?, Btn?>> = emptyList(),
        val sticks: Int = 0,
        val select: Btn? = SELECT,
        val start: Btn = START,
        /** Trigger near the stick (the N64's Z, which sits on the back of the controller). */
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
        // Stella: the joystick button is the RetroPad's B.
        "a2600" -> Spec(Face.ONE, listOf(Btn("●", ICore.BUTTON_A)), select = null)
        "nes", "gb", "gbc" -> Spec(Face.TWO, listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)))
        "gba" -> Spec(Face.TWO, listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)), L_R)
        "sms", "gg" -> Spec(Face.TWO, listOf(Btn("1", ICore.BUTTON_A), Btn("2", ICore.BUTTON_B)), select = null)
        "pce" -> Spec(Face.TWO, listOf(Btn("II", ICore.BUTTON_A), Btn("I", ICore.BUTTON_B)), start = Btn("RUN", ICore.BUTTON_START))
        // Beetle PC-FX: I and II are the RetroPad's A and B, III and IV are X and Y, V and VI are L and R.
        "pcfx" -> Spec(
            Face.SATURN,
            listOf(
                Btn("III", ICore.BUTTON_Y), Btn("II", ICore.BUTTON_A), Btn("I", ICore.BUTTON_B),
                Btn("IV", ICore.BUTTON_X), Btn("V", ICore.BUTTON_L1), Btn("VI", ICore.BUTTON_R1),
            ),
            start = Btn("RUN", ICore.BUTTON_START),
        )
        // Beetle NGP: A and B are the RetroPad's B and A; Option is Start.
        "ngp" -> Spec(
            Face.TWO,
            listOf(Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B)),
            select = null,
            start = Btn("OPTION", ICore.BUTTON_START),
        )
        // Beetle Cygne and Beetle VB: B and A are the RetroPad's B and A.
        "ws" -> Spec(Face.TWO, listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)), select = null)
        "vb" -> Spec(Face.TWO, listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)), L_R)
        // Handy: B and A are the RetroPad's B and A, Option 1 and 2 are L and R, Start pauses.
        "lynx" -> Spec(
            Face.TWO,
            listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)),
            listOf(Btn("OPT 1", ICore.BUTTON_L1) to Btn("OPT 2", ICore.BUTTON_R1)),
            select = null,
            start = Btn("PAUSE", ICore.BUTTON_START),
        )
        // ProSystem: 1 and 2 are the RetroPad's B and A; the console's Select and Pause.
        "a7800" -> Spec(Face.TWO, listOf(Btn("1", ICore.BUTTON_A), Btn("2", ICore.BUTTON_B)), start = Btn("PAUSE", ICore.BUTTON_START))
        // Virtual Jaguar: C, B and A are the RetroPad's Y, B and A; Pause and Option are Select and Start.
        "jaguar" -> Spec(
            Face.THREE,
            listOf(Btn("C", ICore.BUTTON_X), Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)),
            select = Btn("PAUSE", ICore.BUTTON_SELECT),
            start = Btn("OPTION", ICore.BUTTON_START),
        )
        // Gearcoleco: the yellow (left) and red (right) buttons are the RetroPad's
        // B and A; keypad keys 1 and 2 are Y and X.
        "coleco" -> Spec(
            Face.DIAMOND,
            listOf(Btn("2", ICore.BUTTON_Y), Btn("1", ICore.BUTTON_X), Btn("L", ICore.BUTTON_A), Btn("R", ICore.BUTTON_B)),
            select = null,
        )
        // PokeMini: B and A are the RetroPad's B and A, C is R, L shakes the console.
        "pokemini" -> Spec(
            Face.TWO,
            listOf(Btn("B", ICore.BUTTON_A), Btn("A", ICore.BUTTON_B)),
            listOf(Btn("SHAKE", ICore.BUTTON_L1) to Btn("C", ICore.BUTTON_R1)),
            select = null,
        )
        // NeoCD: A, B, C and D are the RetroPad's B, A, Y and X.
        "neocd" -> Spec(
            Face.DIAMOND,
            listOf(Btn("D", ICore.BUTTON_Y), Btn("C", ICore.BUTTON_X), Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B)),
        )
        // BlastEm: the Mega Drive's A, B and C are the RetroPad's B, A and R.
        "md" -> Spec(
            Face.THREE,
            listOf(Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B), Btn("C", ICore.BUTTON_R1)),
            select = null,
        )
        // ClownMDEmu (Mega CD): A, B and C are the RetroPad's Y, B and A; X, Y and Z
        // are L, X and R; Mode is Select.
        "segacd" -> Spec(
            Face.SATURN,
            listOf(
                Btn("A", ICore.BUTTON_X), Btn("B", ICore.BUTTON_A), Btn("C", ICore.BUTTON_B),
                Btn("X", ICore.BUTTON_L1), Btn("Y", ICore.BUTTON_Y), Btn("Z", ICore.BUTTON_R1),
            ),
            select = Btn("MODE", ICore.BUTTON_SELECT),
        )
        "snes", "nds", "dos" -> Spec(Face.DIAMOND, NINTENDO, L_R)
        // PCSX ReARMed and SwanStation start with the digital controller.
        "ps1", "psx" -> Spec(Face.DIAMOND, PLAYSTATION, PS_SHOULDERS)
        "psp" -> Spec(Face.DIAMOND, PLAYSTATION, L_R, sticks = 1)
        "ps2", "ps3" -> Spec(Face.DIAMOND, PLAYSTATION, PS_SHOULDERS, sticks = 2)
        "vita" -> Spec(Face.DIAMOND, PLAYSTATION, L_R, sticks = 2)
        // xemu and Xenia: Xbox positions (A bottom, B right, X left, Y top), LB and
        // RB are L1 and R1, the triggers L2 and R2; Back and Start.
        "xbox", "x360" -> Spec(
            Face.DIAMOND,
            listOf(Btn("Y", ICore.BUTTON_Y), Btn("X", ICore.BUTTON_X), Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B)),
            listOf(
                Btn("LB", ICore.BUTTON_L1) to Btn("RB", ICore.BUTTON_R1),
                Btn("LT", ICore.BUTTON_L2) to Btn("RT", ICore.BUTTON_R2),
            ),
            sticks = 2,
            select = Btn("BACK", ICore.BUTTON_SELECT),
        )
        // Mupen64Plus-Next: A and B are the RetroPad's B and Y, Z is L2, L and R are
        // L and R, the C buttons are the right stick.
        "n64" -> Spec(
            Face.N64,
            listOf(Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_X)),
            L_R,
            sticks = 1,
            select = null,
            nearStick = Btn("Z", ICore.BUTTON_L2),
            cButtons = true,
        )
        // Dolphin: the GameCube's A, B, X and Y are the same names on the RetroPad; L
        // and R (analog) are L2 and R2, Z is R, the C-stick is the right stick.
        "gc" -> Spec(
            Face.GAMECUBE,
            listOf(Btn("A", ICore.BUTTON_B), Btn("B", ICore.BUTTON_A), Btn("X", ICore.BUTTON_Y), Btn("Y", ICore.BUTTON_X)),
            listOf(Btn("L", ICore.BUTTON_L2) to Btn("R", ICore.BUTTON_R2), null to Btn("Z", ICore.BUTTON_R1)),
            sticks = 2,
            select = null,
            rightStickLabel = "C",
        )
        // Dolphin, Classic Controller: L and R are L2 and R2, ZL and ZR are L and R.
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
        // 3DS: Nintendo positions, L and R are L1 and R1, ZL and ZR (New 3DS) are
        // L2 and R2, the Circle Pad is the left stick and the C-Stick the right one.
        // The touch screen is the finger anywhere outside the controls.
        "3ds" -> Spec(
            Face.DIAMOND,
            NINTENDO,
            listOf(
                Btn("L", ICore.BUTTON_L1) to Btn("R", ICore.BUTTON_R1),
                Btn("ZL", ICore.BUTTON_L2) to Btn("ZR", ICore.BUTTON_R2),
            ),
            sticks = 2,
        )
        // Wii U: buttons by position, L and R are L1 and R1, ZL and ZR are L2 and R2.
        "switch", "wiiu" -> Spec(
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
        // Beetle Saturn: A, B and C are the RetroPad's B, A and R; X, Y and Z are Y,
        // X and L; L and R are L2 and R2.
        "saturn" -> Spec(
            Face.SATURN,
            listOf(
                Btn("A", ICore.BUTTON_A), Btn("B", ICore.BUTTON_B), Btn("C", ICore.BUTTON_R1),
                Btn("X", ICore.BUTTON_X), Btn("Y", ICore.BUTTON_Y), Btn("Z", ICore.BUTTON_L1),
            ),
            listOf(Btn("L", ICore.BUTTON_L2) to Btn("R", ICore.BUTTON_R2)),
            select = null,
        )
        // Flycast: Xbox positions (A bottom, B right, X left, Y
        // top); the L and R triggers are L2 and R2.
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
     * Controls for a [w] x [h] pixel screen, with [dp] pixels per dp.
     * In portrait the controller sits below the game; in landscape, in the corners,
     * with the shoulders on top.
     */
    fun layout(console: String, w: Float, h: Float, dp: Float, size: Float = 1f): List<Control> {
        val s = spec(console)
        val out = ArrayList<Control>()
        val portrait = h > w
        // Base size limited by the shorter side, to fit small screens; [size] is the player's.
        val u = minOf(dp, minOf(w, h) / 360f) * size
        val m = 20 * u
        val pillW = 34 * u
        val pillH = 16 * u

        // Left: the main control (D-pad or stick) at the bottom.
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
            // N64 Z: next to the stick; in portrait it doesn't fit there (it touches the
            // buttons) and goes to the right of the D-pad.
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

        // Right: action buttons at the bottom, mirroring the main control.
        // With few buttons, bigger ones (Celeste on the NES is jump and dash all the time).
        val btnR = when (s.style) {
            Face.ONE, Face.TWO -> 34 * u
            Face.THREE -> 31 * u
            else -> 28 * u
        }
        val gap = btnR * 1.9f
        // Center of the buttons: the big ones sit against the edge with the same margin.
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
                // Two rows of three, the top one slightly offset, as on the controller.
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
                // Big A in the middle, B bottom left, X to the right, Y on top.
                out += round(f[0], fx, fy, 34 * u)
                out += round(f[1], fx - 54 * u, fy + 32 * u, 22 * u)
                out += round(f[2], fx + 54 * u, fy - 26 * u, 24 * u)
                out += round(f[3], fx - 18 * u, fy - 58 * u, 24 * u)
                rightTop = fy - 84 * u
            }
            Face.N64 -> {
                // B above and to the left of A, as on the controller.
                out += round(f[0], fx + 8 * u, fy + 20 * u, 34 * u)
                out += round(f[1], fx - 60 * u, fy - 20 * u, 30 * u)
                rightTop = fy - 50 * u
            }
        }

        // C buttons (N64): small diamond above the action buttons.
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

        // Right stick: in landscape, at the bottom between the middle and the buttons; in
        // portrait it doesn't fit there and moves up above the buttons.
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

        // Shoulders: in landscape in the top corners; in portrait above each side of the controller.
        val rows = s.shoulders.size
        val rowGap = 2.6f * pillH
        val firstRowY = if (portrait) minOf(leftTop, rightTop) - 26 * u - pillH - (rows - 1).coerceAtLeast(0) * rowGap else m + pillH
        s.shoulders.forEachIndexed { row, (l, r) ->
            val y = firstRowY + row * rowGap
            if (l != null) out += pill(l, m + pillW, y, pillW, pillH)
            if (r != null) out += pill(r, w - m - pillW, y, pillW, pillH)
        }

        // Select and Start in the middle: at the bottom in landscape; in portrait, on the top
        // row of the controller. In narrow landscape, if the right stick reaches the middle,
        // they move up to the top, between the shoulders.
        val startW = 30 * u
        val pairRight = w / 2 + (if (s.select != null) startW * 2.25f else startW)
        val midY = when {
            portrait -> if (rows > 0) firstRowY else minOf(leftTop, rightTop) - 26 * u - pillH
            // (below the menu button, which sits at the top middle)
            pairRight + 8 * u > rightStickLeft -> m + 2 * MENU_R * u + 8 * u + pillH * 0.8f
            else -> h - m - pillH
        }
        // Game menu: small, at the top middle (over the game, but away from the buttons).
        out += Control(Kind.MENU, w / 2, m + MENU_R * u, MENU_R * u)
        // Rewind and fast-forward on either side of the menu.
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
     * The player's combo buttons ([bits] each, several buttons at once),
     * in a row at mid-height, on the right side; the player drags them wherever they like.
     */
    fun extras(console: String, bits: List<Int>, w: Float, h: Float, dp: Float, size: Float = 1f): List<Control> {
        val u = minOf(dp, minOf(w, h) / 360f) * size
        val r = 24 * u
        return bits.mapIndexed { i, b ->
            Control(Kind.ROUND, w - 20 * u - r - i * 2.4f * r, h * 0.42f, r, bits = b, label = comboLabel(console, b))
        }
    }

    /** The console's buttons, with the names they have on it, to build a combo. */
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

    /** "A+B": the console's names for the buttons in [bits], in the order of [buttons]. */
    fun comboLabel(console: String, bits: Int): String =
        buttons(console).filter { bits and it.second != 0 }.joinToString("+") { it.first }

    private fun round(b: Btn, cx: Float, cy: Float, r: Float, group: Int = FACE) =
        Control(Kind.ROUND, cx, cy, r, bits = b.bits, label = b.label, group = group)

    private fun cButton(label: String, cx: Float, cy: Float, r: Float, px: Float, py: Float) =
        Control(Kind.ROUND, cx, cy, r, label = label, group = C_BUTTONS, pushX = px, pushY = py)

    private fun pill(b: Btn, cx: Float, cy: Float, halfW: Float, halfH: Float) =
        Control(Kind.PILL, cx, cy, halfW, halfH, b.bits, b.label)

    /**
     * D-pad bits for a touch at ([x], [y]): 8 directions, with a
     * margin at the center. [anywhere]: the finger started on the D-pad, so it counts
     * even if it slid off.
     */
    fun dpadBits(c: Control, x: Float, y: Float, anywhere: Boolean): Int {
        val dx = x - c.cx
        val dy = y - c.cy
        val dist = hypot(dx, dy)
        if (dist < c.r * 0.15f) return 0
        if (!anywhere && dist > DPAD_REACH * c.r) return 0
        // Diagonals wider than the straight directions (54° vs 36°): with a finger the diagonal
        // is what slips most, and platformers live on it. sin(18°) = 0.31.
        val t = 0.31f * dist
        var bits = 0
        if (dx > t) bits = bits or ICore.BUTTON_RIGHT
        if (dx < -t) bits = bits or ICore.BUTTON_LEFT
        if (dy > t) bits = bits or ICore.BUTTON_DOWN
        if (dy < -t) bits = bits or ICore.BUTTON_UP
        return bits
    }

    /** Normalized distance (1 = at the edge) from ([x], [y]) to a button; infinity for non-buttons. */
    private fun reach(c: Control, x: Float, y: Float): Float = when (c.kind) {
        Kind.ROUND -> hypot(x - c.cx, y - c.cy) / c.r
        Kind.PILL -> maxOf(abs(x - c.cx) / c.r, abs(y - c.cy) / (c.halfH * 1.4f))
        else -> Float.POSITIVE_INFINITY
    }

    /**
     * The buttons pressed by a finger at ([x], [y]). Between two neighboring
     * buttons of the same group (outside both circles, near the line joining
     * the centers) it presses both; otherwise the closest, with a margin for fat
     * fingers (70% of the radius on action buttons, 20% on the others, 15% of the
     * pills' width).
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
                // Neighbors: close enough for one finger to cover both.
                if (d > a.r + b.r + 1.4f * r) continue
                val da = hypot(x - a.cx, y - a.cy)
                val db = hypot(x - b.cx, y - b.cy)
                // Lens around the point between the edges: up to 0.3 radius beyond
                // the halfway point from each center, outside both circles.
                val gapA = a.r + (d - a.r - b.r) / 2
                val gapB = b.r + (d - a.r - b.r) / 2
                if (da > a.r && db > b.r && da <= gapA + 0.3f * r && db <= gapB + 0.3f * r) return listOf(a, b)
            }
        }
        val best = controls.minByOrNull { reach(it, x, y) } ?: return emptyList()
        // Action buttons register well beyond their drawing (the finger can't see where
        // it touches); the small ones (C, Z, pills) only a little.
        val limit = when {
            best.kind == Kind.PILL -> 1.15f
            best.group == FACE -> 1.7f
            else -> 1.2f
        }
        return if (reach(best, x, y) <= limit) listOf(best) else emptyList()
    }

    fun dpadOf(controls: List<Control>): Control? = controls.firstOrNull { it.kind == Kind.DPAD }

    /** The menu button, if the finger at ([x], [y]) hit it (with a finger margin). */
    fun menuAt(controls: List<Control>, x: Float, y: Float): Control? =
        controls.firstOrNull { it.kind == Kind.MENU && hypot(x - it.cx, y - it.cy) <= it.r * 1.4f }

    /** Fast-forward or rewind, if the finger at ([x], [y]) hit it (with a finger margin). */
    fun actionAt(controls: List<Control>, x: Float, y: Float): Control? = controls
        .filter { it.kind == Kind.ACTION && hypot(x - it.cx, y - it.cy) <= it.r * 1.4f }
        .minByOrNull { hypot(x - it.cx, y - it.cy) }

    /** Radius of the menu button, in dp. */
    private const val MENU_R = 18f

    fun isOnDpad(c: Control, x: Float, y: Float) = hypot(x - c.cx, y - c.cy) <= c.r * DPAD_REACH

    /** How far (in radii) a finger touching down grabs the D-pad. */
    private const val DPAD_REACH = 1.6f

    /**
     * The stick grabbed by a finger that touched down at ([x], [y]): its area goes
     * beyond the drawing (1.5 radii), because the stick is floating and the center
     * becomes where the finger touched down.
     */
    fun stickAt(controls: List<Control>, x: Float, y: Float): Control? = controls
        .filter { it.kind == Kind.STICK && hypot(x - it.cx, y - it.cy) <= it.r * 1.5f }
        .minByOrNull { hypot(x - it.cx, y - it.cy) / it.r }

    /**
     * Stick position for a finger that touched down at ([ax], [ay]) and is now at
     * ([x], [y]): -1 to 1 on each axis (Y down, like Android), within the
     * unit circle. Full travel is 80% of the drawing's radius.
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
