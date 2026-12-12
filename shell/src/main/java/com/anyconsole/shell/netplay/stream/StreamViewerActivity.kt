package com.anyconsole.shell.netplay.stream

import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.os.Bundle
import android.util.Log
import android.view.Gravity
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.anyconsole.core.ICore
import com.anyconsole.shell.PadAxes
import com.anyconsole.shell.R
import com.anyconsole.shell.errors.Failure
import com.anyconsole.shell.errors.text
import com.anyconsole.shell.game.PadMapping
import com.anyconsole.shell.netplay.LocalAddresses
import com.anyconsole.shell.settings.AppLanguage
import com.anyconsole.shell.touch.TouchControlsView
import com.anyconsole.shell.touch.TouchSettings
import com.anyconsole.shell.touch.TouchTracker
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.LinkedBlockingQueue
import kotlin.concurrent.thread

/**
 * Streaming mode, guest side: shows the host's game and sends this device's pad back as another
 * player. There is no game or core here: the picture is H.264 straight onto the screen, the sound
 * PCM into an [AudioTrack], the pad the on-screen controller of the host's console or a physical one.
 */
class StreamViewerActivity : ComponentActivity(), SurfaceHolder.Callback {
    private lateinit var surfaceView: SurfaceView
    private lateinit var touchControls: TouchControlsView
    private lateinit var status: TextView

    @Volatile private var surface: Surface? = null
    /** The decoder went with the Surface: the next video must start from a keyframe. */
    @Volatile private var needKeyframe = false

    @Volatile private var closing = false
    @Volatile private var socket: Socket? = null

    /** Everything going to the host leaves through here, on its own thread (the UI thread can't touch the network). */
    private val outbox = LinkedBlockingQueue<StreamPacket>()

    private var decoder: VideoDecoder? = null
    private var audio: AudioTrack? = null
    private var console = ""
    private var width = 0
    private var height = 0

    // The pad: the on-screen controller and the physical one, merged on every change.
    private var touch = TouchTracker.Output()
    private var padBits = 0
    private var padDpad = 0
    private var lx = 0f
    private var ly = 0f
    private var rx = 0f
    private var ry = 0f
    private var l2 = 0f
    private var r2 = 0f
    private var keyMap: Map<Int, Int> = PadMapping.DEFAULT

    @Volatile private var lastInput: StreamPacket.Input? = null

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(newBase)
        AppLanguage.attach(this, newBase)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowCompat.getInsetsController(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }

        surfaceView = SurfaceView(this).apply {
            holder.addCallback(this@StreamViewerActivity)
            isFocusable = true
            isFocusableInTouchMode = true
        }
        touchControls = TouchControlsView(this).apply { visibility = View.GONE }
        status = TextView(this).apply {
            setTextColor(Color.WHITE)
            textSize = 18f
            gravity = Gravity.CENTER
            text = getString(R.string.stream_connecting)
        }
        setContentView(
            FrameLayout(this).apply {
                setBackgroundColor(Color.BLACK)
                addView(surfaceView)
                addView(touchControls)
                addView(status, FrameLayout.LayoutParams(-1, -1))
            },
        )
        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() = finish()
            },
        )
        surfaceView.requestFocus()

        val host = intent.getStringExtra(EXTRA_HOST)
        val port = intent.getIntExtra(EXTRA_PORT, StreamHost.STREAM_PORT)
        if (host.isNullOrBlank()) return finish()
        thread(name = "stream-guest", isDaemon = true) { connect(host, port) }
    }

    override fun onDestroy() {
        closing = true
        runCatching { socket?.close() }
        super.onDestroy()
    }

    // ---- The surface ----

    override fun surfaceCreated(holder: SurfaceHolder) {
        surface = holder.surface
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, w: Int, h: Int) = Unit

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        surface = null
        // The decoder draws on it: it goes with it, and starts again at the next keyframe.
        releaseDecoder()
        needKeyframe = true
    }

    @Synchronized
    private fun releaseDecoder() {
        decoder?.stop()
        decoder = null
    }

    // ---- The connection ----

    private fun connect(host: String, port: Int) {
        try {
            val s = Socket()
            socket = s
            s.connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS)
            s.tcpNoDelay = true
            s.soTimeout = READ_TIMEOUT_MS
            val input = DataInputStream(BufferedInputStream(s.getInputStream()))
            val output = DataOutputStream(BufferedOutputStream(s.getOutputStream()))

            StreamPacket.write(StreamPacket.Hello(STREAM_PROTOCOL_VERSION), output)
            output.flush()
            val hello = StreamPacket.read(input) as? StreamPacket.Hello ?: throw IOException("no hello")
            if (hello.version != STREAM_PROTOCOL_VERSION) throw OtherVersion(hello.version)
            val config = StreamPacket.read(input) as? StreamPacket.Config ?: throw IOException("no config")

            width = config.width
            height = config.height
            console = config.console
            if (config.sampleRate > 0) audio = openAudio(config.sampleRate)
            runOnUiThread { showControls() }
            thread(name = "stream-guest-out", isDaemon = true) { send(output) }
            thread(name = "stream-guest-drain", isDaemon = true) { drain() }
            thread(name = "stream-guest-beat", isDaemon = true) { heartbeat() }
            receive(input)
        } catch (_: java.io.EOFException) {
            if (!closing) runOnUiThread { showError(getString(R.string.stream_ended)) }
        } catch (_: OtherVersion) {
            if (!closing) runOnUiThread { showError(getString(R.string.stream_other_version)) }
        } catch (e: Exception) {
            Log.w(TAG, "Watching the stream failed", e)
            if (!closing) runOnUiThread { showError(Failure.of(e).text(this, R.string.stream_failed)) }
        } finally {
            closing = true
            releaseDecoder()
            audio?.let { runCatching { it.stop(); it.release() } }
            runCatching { socket?.close() }
        }
    }

    private fun receive(input: DataInputStream) {
        val policy = JitterPolicy()
        var lastAsk = 0L
        fun askKeyframe() {
            val now = System.nanoTime() / 1_000_000
            if (now - lastAsk >= KEYFRAME_ASK_EVERY_MS) {
                lastAsk = now
                outbox.offer(StreamPacket.KeyframeRequest)
            }
        }
        while (!closing) {
            when (val p = StreamPacket.read(input)) {
                is StreamPacket.Video -> {
                    if (needKeyframe) {
                        needKeyframe = false
                        policy.reset()
                    }
                    val decision = policy.onVideo(p.seq, p.ptsUs, p.isKeyframe, System.nanoTime() / 1000)
                    if (decision == Decision.RENDER) {
                        val dec = ensureDecoder()
                        if (dec == null) {
                            // No screen to draw on (app in the background): wait for the next keyframe.
                            policy.reset()
                        } else if (!dec.queueInput(p.data, p.ptsUs, p.isKeyframe)) {
                            // The decoder refused it: what follows has no reference.
                            policy.reset()
                        }
                    }
                    if (policy.needsKeyframe()) askKeyframe()
                }
                is StreamPacket.Audio -> audio?.write(p.data, 0, p.data.size, AudioTrack.WRITE_NON_BLOCKING)
                else -> Unit
            }
        }
    }

    /** The decoder for the current Surface, made on the first video packet after the Surface exists. */
    @Synchronized
    private fun ensureDecoder(): VideoDecoder? {
        decoder?.let { return it }
        val s = surface ?: return null
        return runCatching { VideoDecoder(width, height, s) }.getOrNull()?.also { decoder = it }
    }

    /** Shows what the decoder finished, as soon as it does (not only when the next packet comes). */
    private fun drain() {
        try {
            while (!closing) {
                decoder?.drain()
                Thread.sleep(DRAIN_EVERY_MS)
            }
        } catch (_: Exception) {
            // Ended with the connection.
        }
    }

    private fun send(output: DataOutputStream) {
        try {
            while (!closing) {
                val packet = outbox.poll(200, java.util.concurrent.TimeUnit.MILLISECONDS) ?: continue
                StreamPacket.write(packet, output)
                output.flush()
            }
        } catch (_: Exception) {
            // The receiving side reports how the connection ended.
        }
    }

    /** The host lets go of a pad it hasn't heard from for a while: one held still is repeated. */
    private fun heartbeat() {
        try {
            while (!closing) {
                Thread.sleep(HEARTBEAT_MS)
                lastInput?.takeIf { active(it) }?.let { outbox.offer(it) }
            }
        } catch (_: InterruptedException) {
        }
    }

    private fun active(i: StreamPacket.Input) =
        i.bits != 0 || i.lx != 0f || i.ly != 0f || i.rx != 0f || i.ry != 0f || i.l2 != 0f || i.r2 != 0f || i.pointerFlags != 0

    private fun openAudio(rate: Int): AudioTrack? = runCatching {
        val mask = AudioFormat.CHANNEL_OUT_STEREO
        val min = AudioTrack.getMinBufferSize(rate, mask, AudioFormat.ENCODING_PCM_16BIT)
        // About 100 ms: what the host sends past that is dropped instead of piling up as delay.
        val size = maxOf(min, rate / 10 * 4)
        AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_GAME)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build(),
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setSampleRate(rate)
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setChannelMask(mask)
                    .build(),
            )
            .setBufferSizeInBytes(size)
            .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
            .build()
            .also { it.play() }
    }.getOrNull()

    // ---- On screen ----

    private fun showControls() {
        status.visibility = View.GONE
        val ts = TouchSettings(this)
        keyMap = PadMapping(this, console.takeIf { it.isNotEmpty() }).map()
        touchControls.apply {
            console = this@StreamViewerActivity.console
            size = ts.size
            fade = ts.fade
            haptics = ts.haptics
            alpha = ts.opacity
            extrasFor = ts::extras
            modesFor = ts::modes
            pointer = ts.pointer(console)
            aim = ts.aim
            editsFor = { c, portrait -> ts.edits(c, portrait) }
            onChange = { out ->
                touch = out
                sendPad()
            }
            onMenu = { finish() }
            visibility = View.VISIBLE
        }
    }

    /** [message] is whole: the sentence, and the detail under it when there is one. */
    private fun showError(message: String) {
        touchControls.visibility = View.GONE
        status.visibility = View.VISIBLE
        status.text = message
    }

    /** The host speaks another version of the stream: both need the same AnyConsole. */
    private class OtherVersion(version: Int) : IOException("other stream version: $version")

    // ---- The pad ----

    /** This device's whole pad as player 2 (the host moves it to a free port if that one is taken). */
    private fun sendPad() {
        val t = touch
        val left = t.lx != 0f || t.ly != 0f
        // Wii, as the game screen does: a tap on the pointer area is the remote's A, a long still press its B.
        val click = if (console != "wii") 0 else (if (t.tap) ICore.BUTTON_A else 0) or (if (t.longTap) ICore.BUTTON_B else 0)
        val packet = StreamPacket.Input(
            port = GUEST_PORT,
            bits = padBits or padDpad or t.bits or click,
            lx = if (left) t.lx else lx,
            ly = if (left) t.ly else ly,
            rx = if (t.rx != 0f || t.ry != 0f) t.rx else rx,
            ry = if (t.rx != 0f || t.ry != 0f) t.ry else ry,
            l2 = l2,
            r2 = r2,
            pointerX = t.px,
            pointerY = t.py,
            pointerFlags = if (t.pointerDown) POINTER_DOWN else 0,
        )
        lastInput = packet
        outbox.offer(packet)
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        val bit = keyMap[keyCode] ?: return super.onKeyDown(keyCode, event)
        padBits = padBits or bit
        sendPad()
        return true
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        val bit = keyMap[keyCode] ?: return super.onKeyUp(keyCode, event)
        padBits = padBits and bit.inv()
        sendPad()
        return true
    }

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.isFromSource(InputDevice.SOURCE_JOYSTICK) && event.actionMasked == MotionEvent.ACTION_MOVE) {
            lx = event.getAxisValue(MotionEvent.AXIS_X)
            ly = event.getAxisValue(MotionEvent.AXIS_Y)
            padDpad = PadAxes.dpad(event.getAxisValue(MotionEvent.AXIS_HAT_X), event.getAxisValue(MotionEvent.AXIS_HAT_Y), lx, ly)
            rx = event.getAxisValue(MotionEvent.AXIS_Z)
            ry = event.getAxisValue(MotionEvent.AXIS_RZ)
            l2 = maxOf(event.getAxisValue(MotionEvent.AXIS_LTRIGGER), event.getAxisValue(MotionEvent.AXIS_BRAKE))
            r2 = maxOf(event.getAxisValue(MotionEvent.AXIS_RTRIGGER), event.getAxisValue(MotionEvent.AXIS_GAS))
            sendPad()
            return true
        }
        return super.onGenericMotionEvent(event)
    }

    companion object {
        private const val TAG = "StreamViewer"
        private const val EXTRA_HOST = "com.anyconsole.extra.STREAM_HOST"
        private const val EXTRA_PORT = "com.anyconsole.extra.STREAM_PORT"
        private const val CONNECT_TIMEOUT_MS = 8_000

        /** Nothing for this long (video comes at 30 per second): the host is gone. */
        private const val READ_TIMEOUT_MS = 5_000
        private const val DRAIN_EVERY_MS = 4L
        private const val HEARTBEAT_MS = 250L
        private const val KEYFRAME_ASK_EVERY_MS = 500L

        /** The port this device asks for on the host (the second player). */
        private const val GUEST_PORT = 1
        private const val POINTER_DOWN = 1

        /** Opens the viewer on the host at [target] ("ip" or "ip:port"); false if it isn't an address. */
        fun open(context: Context, target: String): Boolean {
            val (host, port) = LocalAddresses.parseTarget(target, StreamHost.STREAM_PORT) ?: return false
            context.startActivity(
                Intent(context, StreamViewerActivity::class.java)
                    .putExtra(EXTRA_HOST, host)
                    .putExtra(EXTRA_PORT, port),
            )
            return true
        }
    }
}
