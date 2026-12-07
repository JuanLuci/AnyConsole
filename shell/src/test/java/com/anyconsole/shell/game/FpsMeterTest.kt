package com.anyconsole.shell.game

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class FpsMeterTest {

    private val second = 1_000_000_000L

    @Test
    fun fpsEVelocidadePelaDiferenca() {
        val m = FpsMeter()
        assertNull(m.update("""{"runs":100,"frames":50,"fps":60}""", 0))
        // 1 s: 30 frames emulados (metade da velocidade), 30 novos na tela.
        val r = m.update("""{"runs":130,"frames":80,"fps":60}""", second)!!
        assertEquals(30.0, r.fps, 0.001)
        assertEquals(0.5, r.speed!!, 0.001)
        assertEquals("30 FPS · 50%", r.label())
    }

    @Test
    fun semTaxaNativaSoFps() {
        val m = FpsMeter()
        m.update("""{"frames":0}""", 0)
        val r = m.update("""{"frames":120}""", 2 * second)!!
        assertEquals(60.0, r.fps, 0.001)
        assertNull(r.speed)
        assertEquals("60 FPS", r.label())
    }

    @Test
    fun pausaERecargaNaoContam() {
        val m = FpsMeter()
        m.update("""{"runs":0,"frames":0,"fps":60}""", 0)
        m.reset()
        assertNull(m.update("""{"runs":600,"frames":600,"fps":60}""", 30 * second))
        // Recarregou: os contadores voltaram.
        assertNull(m.update("""{"runs":5,"frames":5,"fps":60}""", 31 * second))
        assertEquals(60.0, m.update("""{"runs":65,"frames":65,"fps":60}""", 32 * second)!!.fps, 0.001)
    }

    @Test
    fun tempoDeFrame() {
        val m = FpsMeter()
        m.update("""{"runs":0,"frames":0,"fps":60,"work_ns":0,"work_max_ns":0}""", 0)
        // 60 frames em 1 s, 480 ms de trabalho: 8 ms por frame; o pior foi 15 ms.
        val r = m.update("""{"runs":60,"frames":60,"fps":60,"work_ns":480000000,"work_max_ns":15000000}""", second)!!
        assertEquals(8.0, r.frameMs!!, 0.001)
        assertEquals(15.0, r.worstMs!!, 0.001)
        assertEquals(true, r.timing("pior")!!.endsWith(" ms"))
        // Core antigo, sem medir: sem a linha.
        val old = FpsMeter()
        old.update("""{"runs":0,"frames":0,"fps":60}""", 0)
        assertNull(old.update("""{"runs":60,"frames":60,"fps":60}""", second)!!.timing("pior"))
    }

    @Test
    fun coreSemJogoOuResposta() {
        val m = FpsMeter()
        assertNull(m.update("{}", 0))
        assertNull(m.update("lixo", second))
    }
}
