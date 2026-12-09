package com.anyconsole.shell.netplay.stream

enum class Decision { RENDER, DROP }

class JitterPolicy(
    private val maxFrameAgeUs: Long = 100_000L
) {
    private var lastSeq: Int? = null
    private var waitingKeyframe: Boolean = true // The first frame must always be a keyframe

    fun onVideo(seq: Int, ptsUs: Long, isKeyframe: Boolean, clockUs: Long): Decision {
        if (lastSeq != null) {
            if (seq <= lastSeq!!) {
                // Late or duplicated packet, safely drop it to avoid going backwards in time
                return Decision.DROP
            }
            if (seq != lastSeq!! + 1) {
                // Gap in sequence implies lost packets; the decoder will be corrupted without a new I-frame
                waitingKeyframe = true
            }
        }
        lastSeq = seq

        if (waitingKeyframe) {
            if (!isKeyframe) {
                // Decoder is waiting for a clean slate, P-frames are useless right now
                return Decision.DROP
            }
            // We got our keyframe, stream can recover
            waitingKeyframe = false
        }

        val ageUs = clockUs - ptsUs
        if (ageUs > maxFrameAgeUs) {
            // Frame is too old to be useful for interactive gameplay. The decoder never sees it,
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
    }
}
