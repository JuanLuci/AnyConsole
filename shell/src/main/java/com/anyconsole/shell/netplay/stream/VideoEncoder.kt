package com.anyconsole.shell.netplay.stream

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.view.Surface

/**
 * H.264/AVC encoder fed by a [Surface]: whatever is drawn on [inputSurface] is
 * encoded and handed to [onFrame] as it comes out. [onFrame] runs on the
 * encoder's own thread (never the main one), so it may write to the socket.
 * [onFailure] gets whatever went wrong on that thread.
 */
class VideoEncoder(
    width: Int,
    height: Int,
    bitrate: Int,
    fps: Int,
    private val onFrame: (data: ByteArray, ptsUs: Long, isKeyframe: Boolean) -> Unit,
    private val onFailure: (Exception) -> Unit,
) {
    private val thread = HandlerThread("netplay-venc").also { it.start() }
    private val codec: MediaCodec
    val inputSurface: Surface

    @Volatile private var stopped = false
    private var configBytes: ByteArray? = null // Only touched on the encoder thread

    init {
        val created = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        try {
            val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height).apply {
                setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
                setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
                setInteger(MediaFormat.KEY_FRAME_RATE, fps)
                setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
                // No B-frames: a frame must be usable the moment it is decoded. Variable bitrate: a hard
                // constant one starved fast 3D scenes (blocks), and a still picture needs almost nothing.
                setInteger(MediaFormat.KEY_BITRATE_MODE, MediaCodecInfo.EncoderCapabilities.BITRATE_MODE_VBR)
                setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
                setInteger(MediaFormat.KEY_PRIORITY, 0) // Real time
                // A still picture still produces frames, so the guest's policy keeps seeing the sequence.
                setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 100_000L)
                if (Build.VERSION.SDK_INT >= 30) {
                    setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
                }
            }
            // The callback goes on our own thread (not the creator's looper, maybe the main one), before configure.
            created.setCallback(callback(), Handler(thread.looper))
            created.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            inputSurface = created.createInputSurface()
            created.start()
        } catch (e: Exception) {
            runCatching { created.release() }
            thread.quitSafely()
            throw e
        }
        codec = created
    }

    private fun callback() = object : MediaCodec.Callback() {
        override fun onInputBufferAvailable(codec: MediaCodec, index: Int) {
            // Not used with an input surface
        }

        override fun onOutputBufferAvailable(codec: MediaCodec, index: Int, info: MediaCodec.BufferInfo) {
            if (stopped) return
            try {
                val buffer = codec.getOutputBuffer(index)
                if (buffer != null && info.size > 0) {
                    buffer.position(info.offset)
                    buffer.limit(info.offset + info.size)
                    val chunk = ByteArray(info.size)
                    buffer.get(chunk)
                    deliver(chunk, info)
                }
            } catch (e: Exception) {
                if (!stopped) onFailure(e)
            } finally {
                // Always give the buffer back, or the encoder stalls once its pool is used up.
                runCatching { codec.releaseOutputBuffer(index, false) }
            }
        }

        override fun onError(codec: MediaCodec, e: MediaCodec.CodecException) {
            if (!stopped) onFailure(e)
        }

        override fun onOutputFormatChanged(codec: MediaCodec, format: MediaFormat) {
            // Not needed: the parameter sets come in-band
        }
    }

    private fun deliver(chunk: ByteArray, info: MediaCodec.BufferInfo) {
        if ((info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0) {
            configBytes = chunk
            return
        }
        val isKeyframe = (info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0
        val config = configBytes
        if (isKeyframe && config != null) {
            // SPS/PPS go in front of every keyframe: a guest that joins late, or lost a packet,
            // can only start decoding at a keyframe and without the parameter sets it can't.
            onFrame(config + chunk, info.presentationTimeUs, true)
        } else {
            onFrame(chunk, info.presentationTimeUs, isKeyframe)
        }
    }

    /** The next frame will be a keyframe (the guest asked: it lost something). */
    fun requestKeyframe() {
        if (stopped) return
        runCatching {
            codec.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) })
        }
    }

    fun stop() {
        stopped = true
        runCatching { codec.stop() }
        runCatching { codec.release() }
        runCatching { inputSurface.release() }
        thread.quitSafely()
    }
}
