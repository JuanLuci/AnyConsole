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
 */
class VideoDecoder(
    width: Int,
    height: Int,
    outputSurface: Surface
) {
    private val codec: MediaCodec = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
    private var configured: Boolean = false

    init {
        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height)
        // Enable low-latency decode on Android 11+ (API 30+) where KEY_LOW_LATENCY is supported.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        }
        codec.configure(format, outputSurface, null, 0)
        codec.start()
        configured = true
    }

    fun queueInput(data: ByteArray, ptsUs: Long, isKeyframe: Boolean): Boolean {
        val index = codec.dequeueInputBuffer(10_000L)
        if (index < 0) return false
        val buffer = codec.getInputBuffer(index)
        if (buffer == null) {
            codec.queueInputBuffer(index, 0, 0, ptsUs, 0)
            return false
        }
        buffer.clear()
        buffer.put(data)
        val flags = if (isKeyframe) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0
        codec.queueInputBuffer(index, 0, data.size, ptsUs, flags)
        return true
    }

    fun releaseOutput(): Int {
        val info = MediaCodec.BufferInfo()
        val index = codec.dequeueOutputBuffer(info, 0L)
        if (index >= 0) {
            codec.releaseOutputBuffer(index, true)
        }
        return index
    }

    fun drain() {
        while (releaseOutput() >= 0) {
            // Drain all currently available decoded output buffers
        }
    }

    fun stop() {
        if (!configured) return
        configured = false
        runCatching { codec.stop() }
        runCatching { codec.release() }
    }
}
