package com.anyconsole.shell.game

import org.json.JSONObject
import kotlin.math.roundToInt

/**
 * FPS and speed from the core's counters ([com.anyconsole.core.ICore.getStats]),
 * read every so often: the difference between two readings divided by the time.
 */
class FpsMeter {

    /**
     * [speed]: 1.0 is the console's speed; null if the core doesn't report it.
     * [frameMs]: average work of a frame (emulating and drawing); [worstMs]: the
     * worst since the previous reading. Null if the core doesn't measure it.
     */
    data class Reading(val fps: Double, val speed: Double?, val frameMs: Double? = null, val worstMs: Double? = null) {
        /** "60 FPS · 100%". */
        fun label(): String = buildString {
            append(fps.roundToInt()).append(" FPS")
            speed?.let { append(" · ").append((it * 100).roundToInt()).append('%') }
        }

        /** "8.3 ms · worst 15.1 ms" ([worst] is the word "worst" in the UI language). */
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

    /** Forgets the last reading (the game paused: paused time doesn't count). */
    fun reset() {
        last = null
    }

    /** New reading at [nanos]. Null on the first one, after [reset], or if the core doesn't count frames. */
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
        // Counter went backwards: the game was reloaded.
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
