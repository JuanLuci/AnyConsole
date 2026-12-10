package com.anyconsole.shell.netplay.stream

import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Build
import android.view.Surface

/**
 * Low-latency H.264/AVC decoder rendering directly to an output [Surface].
 *
 * SPS/PPS parameter sets arrive in-band ahead of keyframe data rather than via csd-0.
 * The first packet fed into the decoder must be a keyframe; [JitterPolicy] enforces this
 * by dropping non-keyframes until a keyframe arrives or after packet loss/stale frames.
 *
 * One thread feeds ([queueInput]), drains ([drain]) and stops it; the calls are also
 * synchronized so a late [stop] from another thread can't hit a codec mid-call.
 */
class VideoDecoder(
    width: Int,
    height: Int,
    outputSurface: Surface,
) {
    private val codec: MediaCodec = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
    private var configured: Boolean = false

    init {
        try {
            val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height)
            // A keyframe is far bigger than the default input buffer guessed from the picture size.
            format.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, MAX_INPUT_BYTES)
            // Enable low-latency decode on Android 11+ (API 30+) where KEY_LOW_LATENCY is supported.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
            }
            codec.configure(format, outputSurface, null, 0)
            codec.start()
            configured = true
        } catch (e: Exception) {
            runCatching { codec.release() }
            throw e
        }
    }

    /** False if the packet didn't go in (no free buffer within 10 ms, or too big): the caller should ask for a keyframe. */
    @Synchronized
    fun queueInput(data: ByteArray, ptsUs: Long, isKeyframe: Boolean): Boolean {
        if (!configured) return false
        val index = codec.dequeueInputBuffer(10_000L)
        if (index < 0) return false
        val buffer = codec.getInputBuffer(index)
        if (buffer == null || data.size > buffer.capacity()) {
            // Hand the buffer back empty, or the decoder runs out of them.
            codec.queueInputBuffer(index, 0, 0, ptsUs, 0)
            return false
        }
        buffer.clear()
        buffer.put(data)
        val flags = if (isKeyframe) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0
        codec.queueInputBuffer(index, 0, data.size, ptsUs, flags)
        return true
    }

    /**
     * Shows the newest decoded frame and discards older ones that piled up: after a burst
     * the screen jumps to now instead of replaying the delay.
     */
    @Synchronized
    fun drain() {
        if (!configured) return
        val info = MediaCodec.BufferInfo()
        var pending = -1
        while (true) {
            val index = codec.dequeueOutputBuffer(info, 0L)
            when {
                index >= 0 -> {
                    if (pending >= 0) codec.releaseOutputBuffer(pending, false)
                    pending = index
                }
                // The format or buffers changed: more output may be queued behind it.
                index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED || index == MediaCodec.INFO_OUTPUT_BUFFERS_CHANGED -> Unit
                else -> break
            }
        }
        if (pending >= 0) codec.releaseOutputBuffer(pending, true)
    }

    @Synchronized
    fun stop() {
        if (!configured) return
        configured = false
        runCatching { codec.stop() }
        runCatching { codec.release() }
    }

    private companion object {
        const val MAX_INPUT_BYTES = 2 * 1024 * 1024
    }
}
