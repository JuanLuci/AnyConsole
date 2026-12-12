package com.anyconsole.shell.netplay.stream

import android.graphics.Bitmap
import android.graphics.Paint
import android.graphics.Rect
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import com.anyconsole.shell.errors.Failure
import com.anyconsole.shell.netplay.LocalAddress
import com.anyconsole.shell.netplay.LocalAddresses
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.io.IOException
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

/** Where the host's stream stands. */
sealed interface StreamState {
    data object Idle : StreamState

    /** Waiting for the guest on [port], reachable at [addresses]. */
    data class Waiting(val addresses: List<LocalAddress>, val port: Int) : StreamState

    /** [guest] is watching (its address). */
    data class Streaming(val guest: String) : StreamState
    data class Failed(val failure: Failure) : StreamState
    data object Closed : StreamState
}

/** What the stream takes from the running game (implemented by the game screen). */
interface StreamSource {
    /** Size of the game's view in pixels (0 if it isn't there). */
    val viewWidth: Int
    val viewHeight: Int

    /** The console's key (which on-screen controller the guest shows). */
    val console: String

    /** Copies the game's view into [bitmap]; [done] is called on [handler] with whether it worked. */
    fun grab(bitmap: Bitmap, handler: Handler, done: (Boolean) -> Unit)

    /** Starts copying the game's sound; its sample rate in Hz, 0 if none. */
    fun audioStart(): Int

    /** The sound since the last call: 16-bit little-endian stereo. */
    fun audioPull(): ByteArray
    fun audioStop()

    /** Ports a controller on the host already uses (the guest takes a free one). */
    fun portsInUse(): Set<Int>

    /** The guest's pad, as a player on the host. */
    fun writeInput(pad: StreamPacket.Input)
}

/**
 * Streaming mode, host side: for consoles too heavy for rollback the game runs only here.
 * One guest connects; the game's picture (read from the view, so it works whatever way the core
 * draws) goes to it as H.264 and the sound as raw PCM, and its pad comes back as another
 * player. Everything runs on its own threads; [onState] is called from them.
 */
class StreamHost(private val source: StreamSource, private val onState: (StreamState) -> Unit) {
    @Volatile private var closed = false
    @Volatile private var server: ServerSocket? = null
    @Volatile private var socket: Socket? = null
    @Volatile private var encoder: VideoEncoder? = null
    private var captureThread: HandlerThread? = null

    private val queue = ArrayBlockingQueue<StreamPacket>(QUEUE_SIZE)

    @Volatile private var seq = 0
    private val guestInput = GuestInput(hostPortsInUse = { source.portsInUse() })

    fun start(port: Int = STREAM_PORT, addresses: () -> List<LocalAddress> = LocalAddresses::list) {
        thread(name = "stream-host", isDaemon = true) {
            try {
                val s = ServerSocket()
                server = s
                s.reuseAddress = true
                s.bind(InetSocketAddress(port))
                report(StreamState.Waiting(addresses(), s.localPort))
                val guest = s.accept()
                s.close()
                serve(guest)
            } catch (_: EOFException) {
                report(StreamState.Closed)
            } catch (e: Exception) {
                report(if (closed) StreamState.Closed else failed(e))
            } finally {
                stop()
            }
        }
    }

    /** Ends the stream; the guest sees the connection close. */
    fun stop() {
        if (closed) return
        closed = true
        runCatching { server?.close() }
        runCatching { socket?.close() }
        runCatching { encoder?.stop() }
        runCatching { captureThread?.quitSafely() }
        runCatching { source.audioStop() }
        // Whatever the guest held down is let go.
        guestInput.release()?.let(source::writeInput)
    }

    private fun report(s: StreamState) {
        if (!closed || s is StreamState.Closed) onState(s)
    }

    private fun serve(guest: Socket) {
        socket = guest
        guest.tcpNoDelay = true
        val input = DataInputStream(BufferedInputStream(guest.getInputStream()))
        val output = DataOutputStream(BufferedOutputStream(guest.getOutputStream(), 64 * 1024))

        StreamPacket.write(StreamPacket.Hello(STREAM_PROTOCOL_VERSION), output)
        output.flush()
        val hello = StreamPacket.read(input) as? StreamPacket.Hello ?: throw IOException("no hello")
        if (hello.version != STREAM_PROTOCOL_VERSION) throw IOException("other stream version: ${hello.version}")

        // The picture: the view's size scaled down to at most MAX_SIDE, in multiples of 16 (what encoders like).
        val (width, height) = encodedSize(source.viewWidth, source.viewHeight)
        val rate = source.audioStart()
        StreamPacket.write(StreamPacket.Config(width, height, rate, source.console), output)
        output.flush()

        val enc = VideoEncoder(
            width, height, BITRATE, FPS,
            onFrame = { data, ptsUs, key -> enqueueVideo(data, ptsUs, key) },
            onFailure = { e -> fail(e) },
        )
        encoder = enc
        report(StreamState.Streaming(guest.inetAddress?.hostAddress ?: "?"))

        thread(name = "stream-writer", isDaemon = true) { write(output) }
        startCapture(enc, width, height)
        if (rate > 0) thread(name = "stream-audio", isDaemon = true) { pumpAudio() }

        // The guest's side: its pad, and its asking for a keyframe after losing something.
        while (!closed) {
            when (val p = StreamPacket.read(input)) {
                is StreamPacket.Input -> guestInput.onGuestInput(p, System.currentTimeMillis())?.let(source::writeInput)
                StreamPacket.KeyframeRequest -> enc.requestKeyframe()
                else -> Unit
            }
        }
    }

    private fun failed(e: Exception): StreamState {
        Log.w(TAG, "Streaming failed", e)
        return StreamState.Failed(Failure.of(e))
    }

    private fun fail(e: Exception) {
        if (closed) return
        report(failed(e))
        stop()
    }

    private fun enqueueVideo(data: ByteArray, ptsUs: Long, key: Boolean) {
        val packet = StreamPacket.Video(seq++, ptsUs, key, data)
        if (!queue.offer(packet)) {
            // The guest can't keep up: the picture it misses makes it ask for a keyframe (the sequence has a gap).
            encoder?.requestKeyframe()
        }
    }

    /** Sends what the queue holds, in order. A write that fails is the guest leaving. */
    private fun write(output: DataOutputStream) {
        try {
            var lastWrite = System.nanoTime()
            while (!closed) {
                val packet = queue.poll(200, TimeUnit.MILLISECONDS)
                if (packet == null) {
                    // Nothing to show or play (the host's menu is open: the game is paused and the view still):
                    // an empty sound packet now and then, so the guest knows the host is still there.
                    if (System.nanoTime() - lastWrite > KEEPALIVE_MS * 1_000_000) {
                        StreamPacket.write(StreamPacket.Audio(System.nanoTime() / 1000, ByteArray(0)), output)
                        output.flush()
                        lastWrite = System.nanoTime()
                    }
                    continue
                }
                lastWrite = System.nanoTime()
                StreamPacket.write(packet, output)
                // Only flush when nothing else waits: fewer, bigger writes.
                if (queue.isEmpty()) output.flush()
            }
        } catch (_: Exception) {
            if (!closed) {
                stop()
                report(StreamState.Closed)
            }
        }
    }

    private fun pumpAudio() {
        try {
            while (!closed) {
                val pcm = source.audioPull()
                if (pcm.isNotEmpty()) queue.offer(StreamPacket.Audio(System.nanoTime() / 1000, pcm))
                // Lets go of a guest that stopped talking with a button held.
                guestInput.tick(System.currentTimeMillis())?.let(source::writeInput)
                Thread.sleep(AUDIO_EVERY_MS)
            }
        } catch (_: Exception) {
            // Ended with the stream.
        }
    }

    /** Copies the view [FPS] times a second and draws it on the encoder's Surface. */
    private fun startCapture(enc: VideoEncoder, width: Int, height: Int) {
        val ht = HandlerThread("stream-capture").also { it.start() }
        captureThread = ht
        val handler = Handler(ht.looper)
        val paint = Paint(Paint.FILTER_BITMAP_FLAG)
        val target = Rect(0, 0, width, height)
        var bitmap: Bitmap? = null
        lateinit var tick: Runnable

        fun next(startedMs: Long) {
            val wait = (1000L / FPS - (System.nanoTime() / 1_000_000 - startedMs)).coerceAtLeast(1)
            if (!closed) handler.postDelayed(tick, wait)
        }

        tick = Runnable {
            val started = System.nanoTime() / 1_000_000
            val w = source.viewWidth
            val h = source.viewHeight
            if (closed || w <= 0 || h <= 0) return@Runnable next(started)
            val old = bitmap
            val bmp = if (old != null && old.width == w && old.height == h) {
                old
            } else {
                old?.recycle()
                Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { bitmap = it }
            }
            source.grab(bmp, handler) { ok ->
                if (ok && !closed) {
                    runCatching {
                        val canvas = enc.inputSurface.lockHardwareCanvas()
                        try {
                            canvas.drawBitmap(bmp, null, target, paint)
                        } finally {
                            enc.inputSurface.unlockCanvasAndPost(canvas)
                        }
                    }.onFailure { if (!closed) fail(it as? Exception ?: IOException(it)) }
                }
                next(started)
            }
        }
        handler.post(tick)
    }

    companion object {
        private const val TAG = "StreamHost"

        /** One port above the rollback link's. */
        const val STREAM_PORT = LocalAddresses.DEFAULT_PORT + 1

        const val FPS = 30

        /**
         * Average, in bit/s. 4 Mbit/s was too little for a 3D game in motion (measured on a PS2 game: the
         * picture fell apart into blocks a few frames after each keyframe); a still pixel-art game uses a
         * tenth of whatever is allowed here.
         */
        const val BITRATE = 12_000_000
        private const val KEEPALIVE_MS = 1000L

        /** The longest side of the picture sent. */
        const val MAX_SIDE = 1280
        private const val QUEUE_SIZE = 90
        private const val AUDIO_EVERY_MS = 15L

        /** [w] x [h] scaled to fit [MAX_SIDE], each side a multiple of 16 (at least 16). */
        fun encodedSize(w: Int, h: Int): Pair<Int, Int> {
            if (w <= 0 || h <= 0) return 16 to 16
            val longest = maxOf(w, h)
            // Whole numbers: no float rounding deciding between 1280 and 1279.
            fun side(v: Int) = (if (longest > MAX_SIDE) (v.toLong() * MAX_SIDE / longest).toInt() else v).let { (it / 16 * 16).coerceAtLeast(16) }
            return side(w) to side(h)
        }
    }
}
