package com.anyconsole.shell.game

import org.json.JSONObject
import kotlin.math.roundToInt

/**
 * FPS e velocidade a partir dos contadores do core ([com.anyconsole.core.ICore.getStats]),
 * lidos de tempos em tempos: a diferença entre duas leituras dividida pelo tempo.
 */
class FpsMeter {

    /**
     * [speed]: 1.0 é a velocidade do console; null se o core não informa.
     * [frameMs]: trabalho médio de um frame (emular e desenhar); [worstMs]: o
     * pior desde a leitura anterior. Null se o core não mede.
     */
    data class Reading(val fps: Double, val speed: Double?, val frameMs: Double? = null, val worstMs: Double? = null) {
        /** "60 FPS · 100%". */
        fun label(): String = buildString {
            append(fps.roundToInt()).append(" FPS")
            speed?.let { append(" · ").append((it * 100).roundToInt()).append('%') }
        }

        /** "8,3 ms · pior 15,1 ms" ([worst] é a palavra "pior" no idioma). */
        fun timing(worst: String): String? {
            val avg = frameMs ?: return null
            return buildString {
                append(ms(avg)).append(" ms")
                worstMs?.let { append(" · ").append(worst).append(' ').append(ms(it)).append(" ms") }
            }
        }

        private fun ms(v: Double) = java.text.DecimalFormat("0.0").format(v)
    }

    private class Sample(val nanos: Long, val runs: Long, val frames: Long, val work: Long)

    private var last: Sample? = null

    /** Esquece a última leitura (o jogo pausou: o tempo parado não conta). */
    fun reset() {
        last = null
    }

    /** Nova leitura em [nanos]. Null na primeira, depois de [reset] ou se o core não conta frames. */
    fun update(json: String, nanos: Long): Reading? {
        val o = runCatching { JSONObject(json) }.getOrNull()
        if (o == null || !o.has("frames")) {
            last = null
            return null
        }
        val now = Sample(nanos, o.optLong("runs", -1), o.getLong("frames"), o.optLong("work_ns", -1))
        val prev = last
        last = now
        if (prev == null) return null
        val seconds = (now.nanos - prev.nanos) / 1e9
        // Contador que voltou: o jogo foi recarregado.
        if (seconds <= 0 || now.frames < prev.frames) return null
        val target = o.optDouble("fps", Double.NaN)
        val speed = if (now.runs >= prev.runs && prev.runs >= 0 && target > 0) {
            (now.runs - prev.runs) / seconds / target
        } else {
            null
        }
        val runs = now.runs - prev.runs
        val frameMs = if (now.work >= prev.work && prev.work >= 0 && runs > 0) (now.work - prev.work) / runs / 1e6 else null
        val worstMs = o.optLong("work_max_ns", -1).takeIf { it >= 0 && frameMs != null }?.let { it / 1e6 }
        return Reading((now.frames - prev.frames) / seconds, speed, frameMs, worstMs)
    }
}
