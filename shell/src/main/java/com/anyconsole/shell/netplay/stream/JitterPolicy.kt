package com.anyconsole.shell.netplay.stream

enum class Decision { RENDER, DROP }

/**
 * The guest's say on each video packet: show it or drop it, and whether a new
 * keyframe must be asked for. H.264 deltas are useless without every frame
 * before them, so anything that stops a frame from reaching the decoder (a gap
 * in the sequence, a frame too late to show) means "wait for the next keyframe".
 */
class JitterPolicy(
    private val maxFrameAgeUs: Long = 100_000L,
) {
    private var lastSeq: Int? = null
    private var waitingKeyframe: Boolean = true // The first frame must always be a keyframe

    /**
     * Smallest `clockUs - ptsUs` seen: the two devices' clocks are unrelated, so
     * the difference means nothing by itself; this is the offset plus the best
     * delivery the link has shown, and a frame's lateness is how far above it it is.
     */
    private var baseUs: Long? = null

    fun onVideo(seq: Int, ptsUs: Long, isKeyframe: Boolean, clockUs: Long): Decision {
        val last = lastSeq
        if (last != null) {
            if (seq <= last) {
                // Late or duplicated packet, safely drop it to avoid going backwards in time
                return Decision.DROP
            }
            if (seq != last + 1) {
                // Gap in sequence implies lost packets; the decoder will be corrupted without a new I-frame
                waitingKeyframe = true
            }
        }
        lastSeq = seq

        val apparent = clockUs - ptsUs
        val base = baseUs?.let { minOf(it, apparent) } ?: apparent
        baseUs = base

        if (waitingKeyframe) {
            if (!isKeyframe) {
                // Decoder is waiting for a clean slate, P-frames are useless right now
                return Decision.DROP
            }
            // We got our keyframe, stream can recover
            waitingKeyframe = false
        }

        if (apparent - base > maxFrameAgeUs) {
            // Frame is too late to be useful for interactive gameplay. The decoder never sees it,
            // so what follows (even after a dropped keyframe) has no reference: ask for a new keyframe.
            waitingKeyframe = true
            return Decision.DROP
        }

        // Frame arrived in time and decoder state is intact
        return Decision.RENDER
    }

    fun needsKeyframe(): Boolean = waitingKeyframe

    fun reset() {
        lastSeq = null
        waitingKeyframe = true
        baseUs = null
    }
}
