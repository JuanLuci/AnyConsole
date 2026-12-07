package com.anyconsole.shell.game

import org.json.JSONObject
import kotlin.math.roundToInt

/**
 * FPS e velocidade a partir dos contadores do core ([com.anyconsole.core.ICore.getStats]),
 * lidos de tempos em tempos: a diferença entre duas leituras dividida pelo tempo.
 */
class FpsMeter {

    /** [speed]: 1.0 é a velocidade do console; null se o core não informa. */
    data class Reading(val fps: Double, val speed: Double?) {
        /** "60 FPS · 100%". */
        fun label(): String = buildString {
            append(fps.roundToInt()).append(" FPS")
            speed?.let { append(" · ").append((it * 100).roundToInt()).append('%') }
        }
    }

    private class Sample(val nanos: Long, val runs: Long, val frames: Long)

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
        val now = Sample(nanos, o.optLong("runs", -1), o.getLong("frames"))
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
        return Reading((now.frames - prev.frames) / seconds, speed)
    }
}
