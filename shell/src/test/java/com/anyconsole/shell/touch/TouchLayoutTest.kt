package com.anyconsole.shell.touch

import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TouchLayoutTest {

    // Celular deitado: 2400 x 1080, 2,75 px por dp.
    private val w = 2400f
    private val h = 1080f
    private val dp = 2.75f

    private fun labels(console: String) = TouchLayout.layout(console, w, h, dp).filter { it.label.isNotEmpty() && it.kind != TouchLayout.Kind.ACTION }.map { it.label }

    private fun bitsAt(cs: List<TouchLayout.Control>, x: Float, y: Float) =
        TouchLayout.buttonsAt(cs, x, y).fold(0) { m, c -> m or c.bits }

    @Test
    fun eachConsoleGetsItsOwnButtons() {
        assertEquals(listOf("B", "A", "SELECT", "START"), labels("nes"))
        assertEquals(listOf("B", "A", "L", "R", "SELECT", "START"), labels("gba"))
        assertEquals(listOf("A", "B", "C", "START"), labels("md"))
        // Em paisagem a fileira de cima é a de trás (L2/R2).
        assertEquals(listOf("△", "□", "✕", "○", "L2", "R2", "L1", "R1", "SELECT", "START"), labels("ps1"))
        assertEquals(listOf("●", "START"), labels("a2600"))
        assertEquals(listOf("Z", "A", "B", "C▲", "C◀", "C▼", "C▶", "L", "R", "START"), labels("n64"))
        assertEquals(listOf("A", "B", "X", "Y", "C", "L", "R", "Z", "START"), labels("gc"))
        assertEquals(listOf("A", "X", "B", "Y", "C", "Z", "L", "R", "START"), labels("saturn"))
        assertEquals(listOf("Y", "X", "A", "B", "L", "R", "START"), labels("dc"))
    }

    @Test
    fun analogConsolesGetSticks() {
        fun sticks(console: String) = TouchLayout.layout(console, w, h, dp).filter { it.kind == TouchLayout.Kind.STICK }.map { it.stick }
        assertEquals(emptyList<Int>(), sticks("snes"))
        assertEquals(emptyList<Int>(), sticks("ps1"))
        assertEquals(listOf(1), sticks("psp"))
        assertEquals(listOf(1), sticks("n64"))
        assertEquals(listOf(1), sticks("dc"))
        assertEquals(listOf(1, 2), sticks("ps2"))
        assertEquals(listOf(1, 2), sticks("gc"))
        // Com analógico o direcional continua, menor.
        assertTrue(TouchLayout.dpadOf(TouchLayout.layout("psp", w, h, dp))!!.r < TouchLayout.dpadOf(TouchLayout.layout("snes", w, h, dp))!!.r)
    }

    @Test
    fun buttonsFollowEachCoreMapping() {
        fun bit(console: String, label: String) = TouchLayout.layout(console, w, h, dp).first { it.label == label }.bits
        // Mupen64Plus-Next: A = B do RetroPad (ICore A), B = Y (ICore X), Z = L2.
        assertEquals(ICore.BUTTON_A, bit("n64", "A"))
        assertEquals(ICore.BUTTON_X, bit("n64", "B"))
        assertEquals(ICore.BUTTON_L2, bit("n64", "Z"))
        // Dolphin: A do GameCube = A do RetroPad (ICore B); L/R = L2/R2; Z = R.
        assertEquals(ICore.BUTTON_B, bit("gc", "A"))
        assertEquals(ICore.BUTTON_L2, bit("gc", "L"))
        assertEquals(ICore.BUTTON_R1, bit("gc", "Z"))
        // Beetle Saturn: C = R, Z = L.
        assertEquals(ICore.BUTTON_R1, bit("saturn", "C"))
        assertEquals(ICore.BUTTON_L1, bit("saturn", "Z"))
        // Flycast: gatilhos L2/R2.
        assertEquals(ICore.BUTTON_R2, bit("dc", "R"))
    }

    @Test
    fun everythingFitsOnScreenAndNothingOverlaps() {
        val consoles = listOf(
            "nes", "gba", "snes", "md", "ps1", "ps2", "psp", "nds", "sms", "pce", "a2600", "dos", "n64", "gc", "wii", "saturn", "dc", "",
        )
        for (console in consoles) {
            for ((cw, ch) in listOf(w to h, h to w, 1280f to 720f, 720f to 1280f)) {
                val cs = TouchLayout.layout(console, cw, ch, dp)
                for (c in cs) {
                    val halfH = if (c.kind == TouchLayout.Kind.PILL) c.halfH else c.r
                    assertTrue("$console ${c.label} fora da tela em ${cw}x$ch", c.cx - c.r >= 0 && c.cx + c.r <= cw && c.cy - halfH >= 0 && c.cy + halfH <= ch)
                }
                for (i in cs.indices) for (j in i + 1 until cs.size) {
                    val a = cs[i]
                    val b = cs[j]
                    val ah = if (a.kind == TouchLayout.Kind.PILL) a.halfH else a.r
                    val bh = if (b.kind == TouchLayout.Kind.PILL) b.halfH else b.r
                    val round = a.kind != TouchLayout.Kind.PILL && b.kind != TouchLayout.Kind.PILL
                    val apart = if (round) {
                        kotlin.math.hypot(a.cx - b.cx, a.cy - b.cy) >= a.r + b.r
                    } else {
                        kotlin.math.abs(a.cx - b.cx) >= a.r + b.r || kotlin.math.abs(a.cy - b.cy) >= ah + bh
                    }
                    assertTrue("$console: ${a.kind} ${a.label} e ${b.kind} ${b.label} se sobrepõem em ${cw}x$ch", apart)
                }
            }
        }
    }

    @Test
    fun nesAIsTheRightButtonAndBetweenPressesBoth() {
        val cs = TouchLayout.layout("nes", w, h, dp)
        val a = cs.first { it.label == "A" }
        val b = cs.first { it.label == "B" }
        assertTrue(a.cx > b.cx)
        // Posicional: o botão da direita é o BUTTON_B do ICore (o A do RetroPad).
        assertEquals(ICore.BUTTON_B, bitsAt(cs, a.cx, a.cy))
        assertEquals(ICore.BUTTON_A, bitsAt(cs, b.cx, b.cy))
        // Entre os dois: B+A (correr e pular).
        assertEquals(ICore.BUTTON_A or ICore.BUTTON_B, bitsAt(cs, (a.cx + b.cx) / 2, (a.cy + b.cy) / 2))
        // Na borda de um, fora do meio: só ele.
        assertEquals(ICore.BUTTON_B, bitsAt(cs, a.cx + a.r * 1.1f, a.cy))
        assertEquals(0, bitsAt(cs, w / 2, h / 3))
        // Errou o botão por meio raio pra fora: ainda é ele.
        assertEquals(ICore.BUTTON_B, bitsAt(cs, a.cx, a.cy - a.r * 1.5f))
        assertEquals(ICore.BUTTON_A, bitsAt(cs, b.cx - b.r * 1.5f, b.cy))
    }

    @Test
    fun diamondNeighborsCombineButOppositesDoNot() {
        val cs = TouchLayout.layout("snes", w, h, dp)
        val top = cs.first { it.label == "X" }
        val right = cs.first { it.label == "A" }
        val left = cs.first { it.label == "Y" }
        assertEquals(ICore.BUTTON_Y or ICore.BUTTON_B, bitsAt(cs, (top.cx + right.cx) / 2, (top.cy + right.cy) / 2))
        // Bem no meio do losango (entre os opostos) não aperta nada.
        assertEquals(0, bitsAt(cs, (left.cx + right.cx) / 2, (left.cy + right.cy) / 2))
    }

    @Test
    fun everyLayoutHasAMenuButtonThatIsNotAGameButton() {
        for (console in listOf("nes", "ps2", "n64", "gc")) {
            val cs = TouchLayout.layout(console, w, h, dp)
            val menu = cs.single { it.kind == TouchLayout.Kind.MENU }
            assertEquals(menu, TouchLayout.menuAt(cs, menu.cx, menu.cy))
            assertEquals(0, bitsAt(cs, menu.cx, menu.cy))
        }
    }

    @Test
    fun dpadHasEightDirectionsAndADeadZone() {
        val d = TouchLayout.dpadOf(TouchLayout.layout("nes", w, h, dp))!!
        val r = d.r
        assertEquals(0, TouchLayout.dpadBits(d, d.cx + r * 0.1f, d.cy, anywhere = false))
        assertEquals(ICore.BUTTON_RIGHT, TouchLayout.dpadBits(d, d.cx + r * 0.8f, d.cy + r * 0.1f, anywhere = false))
        assertEquals(ICore.BUTTON_UP, TouchLayout.dpadBits(d, d.cx, d.cy - r * 0.8f, anywhere = false))
        assertEquals(ICore.BUTTON_DOWN or ICore.BUTTON_LEFT, TouchLayout.dpadBits(d, d.cx - r * 0.6f, d.cy + r * 0.6f, anywhere = false))
        // A diagonal é mais larga que as retas: 30° do eixo já é diagonal, 15° ainda é reta.
        fun at(deg: Double) = TouchLayout.dpadBits(
            d,
            d.cx + r * 0.7f * kotlin.math.cos(Math.toRadians(deg)).toFloat(),
            d.cy - r * 0.7f * kotlin.math.sin(Math.toRadians(deg)).toFloat(),
            anywhere = false,
        )
        assertEquals(ICore.BUTTON_RIGHT or ICore.BUTTON_UP, at(30.0))
        assertEquals(ICore.BUTTON_RIGHT or ICore.BUTTON_UP, at(60.0))
        assertEquals(ICore.BUTTON_RIGHT, at(15.0))
        assertEquals(ICore.BUTTON_UP, at(75.0))
        // O dedo pega o direcional um pouco fora do desenho.
        assertTrue(TouchLayout.isOnDpad(d, d.cx + r * 1.5f, d.cy))
        // Longe do direcional: só conta se o dedo começou nele.
        assertEquals(0, TouchLayout.dpadBits(d, d.cx + r * 3, d.cy, anywhere = false))
        assertEquals(ICore.BUTTON_RIGHT, TouchLayout.dpadBits(d, d.cx + r * 3, d.cy, anywhere = true))
    }
}
