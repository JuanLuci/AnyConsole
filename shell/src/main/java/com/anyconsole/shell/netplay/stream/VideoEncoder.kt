package com.anyconsole.shell.netplay.stream

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.os.Build
import android.os.Bundle
import android.view.Surface

class VideoEncoder(
    width: Int,
    height: Int,
    bitrate: Int,
    fps: Int,
    private val onFrame: (data: ByteArray, ptsUs: Long, isKeyframe: Boolean) -> Unit,
    private val onError: (Exception) -> Unit
) {
    private val codec: MediaCodec
    val inputSurface: Surface
    private var configBytes: ByteArray? = null

    init {
        codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
            setInteger(MediaFormat.KEY_FRAME_RATE, fps)
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
            if (Build.VERSION.SDK_INT >= 30) {
                setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
            }
        }

        codec.setCallback(object : MediaCodec.Callback() {
            override fun onInputBufferAvailable(codec: MediaCodec, index: Int) {
                // Not used with input surface
            }

            override fun onOutputBufferAvailable(codec: MediaCodec, index: Int, info: MediaCodec.BufferInfo) {
                try {
                    val buffer = codec.getOutputBuffer(index)
                    if (buffer != null && info.size > 0) {
                        buffer.position(info.offset)
                        buffer.limit(info.offset + info.size)
                        val chunk = ByteArray(info.size)
                        buffer.get(chunk)

                        val isConfig = (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0
                        val isKeyframe = (info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0

                        if (isConfig) {
                            configBytes = chunk
                        } else {
                            // We prefix SPS/PPS (configBytes) to keyframes because network packets can drop 
                            // or a guest can join late. Without the initial configuration parameters (SPS/PPS), 
                            // the decoder will fail to decode the I-frame and the video stream will be corrupted.
                            // Prepending it guarantees the decoder always has the necessary context to recover.
                            if (isKeyframe && configBytes != null) {
                                val config = configBytes!!
                                val combined = ByteArray(config.size + chunk.size)
                                System.arraycopy(config, 0, combined, 0, config.size)
                                System.arraycopy(chunk, 0, combined, config.size, chunk.size)
                                onFrame(combined, info.presentationTimeUs, true)
                            } else {
                                onFrame(chunk, info.presentationTimeUs, isKeyframe)
                            }
                        }
                    }
                    codec.releaseOutputBuffer(index, false)
                } catch (e: Exception) {
                    onError(e)
                }
            }

            override fun onError(codec: MediaCodec, e: MediaCodec.CodecException) {
                onError(e)
            }

            override fun onOutputFormatChanged(codec: MediaCodec, format: MediaFormat) {
                // Ignored
            }
        })

        codec.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        inputSurface = codec.createInputSurface()
        codec.start()
    }

    fun requestKeyframe() {
        runCatching {
            val params = Bundle().apply {
                putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0)
            }
            codec.setParameters(params)
        }
    }

    fun stop() {
        runCatching { codec.stop() }
        runCatching { codec.release() }
        runCatching { inputSurface.release() }
    }
}
