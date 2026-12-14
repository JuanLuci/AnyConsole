package com.anyconsole.shell

import android.content.ClipData
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.res.Configuration
import android.net.Uri
import android.net.wifi.WifiManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.SpannableString
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.hardware.Sensor
import android.hardware.input.InputManager
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.os.RemoteException
import android.os.SystemClock
import android.provider.OpenableColumns
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Gravity
import android.view.SurfaceHolder
import android.view.Surface
import android.view.SurfaceView
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.TextView
import android.widget.Toast
import android.content.ContentValues
import android.graphics.Bitmap
import android.os.Environment
import android.provider.MediaStore
import android.view.PixelCopy
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.OnBackPressedCallback
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ComposeView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import android.util.Log
import com.anyconsole.core.ICore
import com.anyconsole.core.InputChannel
import com.anyconsole.shell.library.GpuDriverVault
import com.anyconsole.shell.game.CoreOption
import com.anyconsole.shell.game.CoreOptionStore
import com.anyconsole.shell.game.Cheat
import com.anyconsole.shell.game.CheatStore
import com.anyconsole.shell.game.Cheats
import com.anyconsole.shell.game.CheatsState
import com.anyconsole.shell.game.Discs
import com.anyconsole.shell.cheevos.Cheevos
import com.anyconsole.shell.cheevos.CheevosSession
import com.anyconsole.shell.game.FpsMeter
import com.anyconsole.shell.settings.MAX_RUNAHEAD
import com.anyconsole.shell.game.Rumble
import com.anyconsole.shell.game.nextSpeed
import com.anyconsole.shell.game.GameMenu
import com.anyconsole.shell.game.GameMenuActions
import com.anyconsole.shell.game.ExtrasState
import com.anyconsole.shell.touch.TouchLayout
import com.anyconsole.shell.game.MenuPage
import com.anyconsole.shell.game.NetplayState
import com.anyconsole.shell.game.OptionsState
import com.anyconsole.shell.game.Hotkey
import com.anyconsole.shell.game.PadMapping
import com.anyconsole.shell.game.PadPorts
import com.anyconsole.shell.game.PadState
import com.anyconsole.shell.game.SaveStates
import com.anyconsole.shell.game.SlotConfirm
import com.anyconsole.shell.game.WiiAim
import com.anyconsole.shell.game.WiiMotion
import com.anyconsole.shell.game.WiiRemote
import com.anyconsole.shell.game.WiiRemoteStore
import com.anyconsole.shell.profile.CoreOptionLayers
import com.anyconsole.shell.profile.ProfileCores
import com.anyconsole.shell.profile.ProfileResolver
import com.anyconsole.shell.profile.readDeviceInfo
import com.anyconsole.shell.profile.readProfileRules
import com.anyconsole.shell.errors.Failure
import com.anyconsole.shell.errors.text
import com.anyconsole.shell.settings.AppLanguage
import com.anyconsole.shell.settings.AppSettings
import com.anyconsole.shell.settings.GameOverrides
import com.anyconsole.shell.settings.GameView
import com.anyconsole.shell.touch.AimCurve
import com.anyconsole.shell.touch.AimPrefs
import com.anyconsole.shell.touch.TouchControlsView
import com.anyconsole.shell.touch.TouchSettings
import com.anyconsole.shell.ui.theme.AnyConsoleTheme
import com.anyconsole.shell.ui.theme.ThemeStore
import com.anyconsole.shell.touch.TouchTracker
import com.anyconsole.shell.netplay.GameFingerprint
import com.anyconsole.shell.netplay.LocalAddresses
import com.anyconsole.shell.netplay.LinkQuality
import com.anyconsole.shell.netplay.NetIdentity
import com.anyconsole.shell.netplay.NetLink
import com.anyconsole.shell.netplay.NetState
import com.anyconsole.shell.netplay.OptionDiff
import com.anyconsole.shell.netplay.PlayBridge
import com.anyconsole.shell.netplay.stream.StreamHost
import com.anyconsole.shell.netplay.stream.StreamPacket
import com.anyconsole.shell.netplay.stream.StreamSource
import com.anyconsole.shell.netplay.stream.StreamState
import java.io.File
import java.io.IOException
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Game screen. Connects to the core's Service (another process), hands over
 * the ROM, the Surface and the input channel.
 *
 * Every call to the core goes through [coreThread]: binder calls are synchronous
 * and loadGame() can take a while, so none of this can run on the main thread.
 * A single thread also keeps the calls in order.
 *
 * Input doesn't use binder: each event is written straight into shared memory
 * ([input]), on the main thread, and the core reads it once per frame.
 */
class GameActivity : ComponentActivity(), SurfaceHolder.Callback, ServiceConnection {

    private val coreThread: ExecutorService = Executors.newSingleThreadExecutor { Thread(it, "core-ipc") }

    @Volatile
    private var core: ICore? = null
    private var surface: android.view.Surface? = null
    private var bound = false
    private lateinit var surfaceView: SurfaceView
    private lateinit var touchControls: TouchControlsView
    private lateinit var menuView: ComposeView

    // ---- Game menu (state read by Compose) ----
    private var menuOpen by mutableStateOf(false)
    private var slots by mutableStateOf(emptyList<SaveStates.Slot>())
    private var touchShown by mutableStateOf(true)
    private var menuPage by mutableStateOf(MenuPage.MAIN)
    private var options by mutableStateOf(OptionsState())
    private var pad by mutableStateOf(PadState())
    /** Save over or load, waiting for confirmation. */
    private var confirm by mutableStateOf<SlotConfirm?>(null)

    /** Game vibration (API 7). Reads [core] from another thread: hence its @Volatile. */
    private val rumble by lazy { Rumble(this) { core.takeIf { apiVersion >= 7 && appSettings.rumble && !menuOpen } } }
    /** Game speed (1 is normal); goes back to normal with each game. */
    private var speed = 1f
    /** The game's discs (API 7), read when the menu opens. */
    private var discs by mutableStateOf<Discs?>(null)
    private var cheats by mutableStateOf(CheatsState())
    private var extras by mutableStateOf(ExtrasState())
    /** File to save the on-screen controller to ([TouchSettings.export]). */
    private val exportTouchFile = registerForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri == null) return@registerForActivityResult
        val text = touchSettings.export(touchControls.console, gameId)
        val ok = runCatching { contentResolver.openOutputStream(uri)?.use { it.write(text.toByteArray()) } != null }.getOrDefault(false)
        toast(getString(if (ok) R.string.touch_exported else R.string.menu_state_failed))
    }
    private val importTouchFile = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@registerForActivityResult
        val text = runCatching { contentResolver.openInputStream(uri)?.use { it.reader().readText() } }.getOrNull()
        if (text == null || !touchSettings.import(touchControls.console, text, gameId)) {
            toast(getString(R.string.touch_import_bad))
            return@registerForActivityResult
        }
        touchControls.reload()
        toast(getString(R.string.touch_imported))
    }
    private val cheatStore by lazy { CheatStore(this, gameId) }
    /** The core accepted cheats last time (hidden when it refuses). */
    @Volatile private var cheatsSupported = true
    /** .cht file picked in the system picker. */
    private val importCht = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@registerForActivityResult
        val text = runCatching { contentResolver.openInputStream(uri)?.use { it.reader().readText() } }.getOrNull()
        val found = text?.let(Cheats::parseCht).orEmpty()
        if (found.isEmpty()) {
            toast(getString(R.string.cheats_import_none))
            return@registerForActivityResult
        }
        applyCheats(cheats.list + found)
        toast(resources.getQuantityString(R.plurals.cheats_imported, found.size, found.size))
    }

    // ---- RetroAchievements (API 7, with the account signed in) ----
    private val cheevosAccount by lazy { Cheevos.Account(this) }
    @Volatile private var cheevos: CheevosSession? = null
    /** Hardcore mode in effect for this game (fixed from start to end). */
    @Volatile private var hardcore = false
    /** The game has achievements (the core identified it): shows the button in the menu. */
    private var cheevosOn by mutableStateOf(false)
    /** The achievements page list; null while loading. */
    private var achievements by mutableStateOf<Cheevos.Achievements?>(null)

    // ---- Online multiplayer (see netplay/NetLink): the connection, then playing together by rollback ----
    private var net: NetLink? = null
    private var netState by mutableStateOf<NetState>(NetState.Idle)
    private var netIsHost by mutableStateOf(false)
    private val netPrefs by lazy { getSharedPreferences("netplay", MODE_PRIVATE) }

    /**
     * Held while there is a connection: the Wi-Fi stays out of its power-save mode (its radio
     * sleeping between packets adds tens of milliseconds to the first one). Low latency mode
     * only works with this app in front and the screen on, which is how a game is played.
     */
    private var wifiLock: WifiManager.WifiLock? = null

    private fun holdWifi() {
        if (wifiLock != null) return
        val wifi = applicationContext.getSystemService(WifiManager::class.java) ?: return
        wifiLock = runCatching {
            wifi.createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "anyconsole:netplay").apply {
                setReferenceCounted(false)
                acquire()
            }
        }.getOrNull()
    }

    private fun releaseWifi() {
        runCatching { wifiLock?.takeIf { it.isHeld }?.release() }
        wifiLock = null
    }

    /** Starts a new connection, dropping the one before; only the current one's states reach the menu. */
    private fun startNet(asHost: Boolean, go: (NetLink) -> Unit) {
        net?.close()
        holdWifi()
        lateinit var link: NetLink
        link = NetLink(::netIdentity) { s ->
            runOnUiThread {
                if (net === link) {
                    announceNewOptionDiffs(netState, s)
                    netState = s
                    updateNetBadge()
                }
            }
        }
        // An older core has no rollback: the link only checks the connection then.
        if (apiVersion >= 9) link.bridge = playBridge
        link.onTimings = { Log.i(TAG, it) }
        net = link
        netIsHost = asHost
        netState = NetState.Idle
        updateNetBadge()
        go(link)
    }

    /**
     * During a game, a core option that starts to differ on the two devices (changed on either
     * one) is said at once: the player is in the game, not on the online page.
     */
    private fun announceNewOptionDiffs(before: NetState, after: NetState) {
        if (before !is NetState.Playing || after !is NetState.Playing) return
        val new = OptionDiff.appeared(before.optionDiffs, after.optionDiffs)
        if (new.isEmpty()) return
        val keys = new.joinToString(", ") { OptionDiff.shorten(it.key, OptionDiff.KEY_MAX) }
        toast(getString(R.string.netplay_options_now_differ, after.peer, keys))
    }

    /** Top right while playing online: a dot (green, yellow, red) and the ping, so a bad link is not a mystery. */
    private lateinit var netBadge: TextView

    private fun netBadgeOverlay(): TextView {
        val density = resources.displayMetrics.density
        val margin = (8 * density).toInt()
        return TextView(this).apply {
            visibility = View.GONE
            setTextColor(Color.WHITE)
            textSize = 12f
            typeface = Typeface.MONOSPACE
            setPadding((6 * density).toInt(), (2 * density).toInt(), (6 * density).toInt(), (2 * density).toInt())
            background = GradientDrawable().apply {
                setColor(Color.argb(140, 0, 0, 0))
                cornerRadius = 4 * density
            }
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP or Gravity.END,
            ).apply { setMargins(margin, margin, margin, margin) }
            ViewCompat.setOnApplyWindowInsetsListener(this) { v, insets ->
                val cut = insets.getInsets(WindowInsetsCompat.Type.displayCutout())
                // Landscape: the on-screen controller's R sits in the top right corner, the text goes below it.
                val landscape = v.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
                val top = if (landscape) (FPS_BELOW_SHOULDERS_DP * density).toInt() else margin
                (v.layoutParams as FrameLayout.LayoutParams).setMargins(margin, cut.top + top, cut.right + margin, margin)
                v.requestLayout()
                insets
            }
        }
    }

    private fun updateNetBadge() {
        val s = netState as? NetState.Playing
        val quality = s?.let { NetLink.linkQuality(it.pingMs, it.worstMs) }
        if (s == null || quality == null) {
            netBadge.visibility = View.GONE
            return
        }
        val color = when (quality) {
            LinkQuality.Good -> Color.rgb(80, 220, 110)
            LinkQuality.Fair -> Color.rgb(250, 200, 60)
            LinkQuality.Poor -> Color.rgb(240, 80, 80)
        }
        netBadge.text = SpannableString("● ${s.pingMs} ms").apply {
            setSpan(ForegroundColorSpan(color), 0, 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        netBadge.visibility = View.VISIBLE
    }

    // ---- Streaming mode, host side (see netplay/stream/StreamHost): a guest watches this game and plays as another player ----
    private var stream: StreamHost? = null
    private var streamState by mutableStateOf<StreamState>(StreamState.Idle)

    /** What the stream takes from this game: the picture from the view, the sound from the core, the guest's pad as a player. */
    private val streamSource = object : StreamSource {
        override val viewWidth get() = surfaceView.width
        override val viewHeight get() = surfaceView.height
        override val console get() = intent.getStringExtra(EXTRA_CONSOLE).orEmpty()

        override fun grab(bitmap: Bitmap, handler: Handler, done: (Boolean) -> Unit) {
            if (surface == null) return done(false)
            runCatching { PixelCopy.request(surfaceView, bitmap, { done(it == PixelCopy.SUCCESS) }, handler) }
                .onFailure { done(false) }
        }

        override fun audioStart(): Int = runCatching { core?.streamAudioStart() }.getOrNull() ?: 0
        override fun audioPull(): ByteArray = runCatching { core?.streamAudioPull() }.getOrNull() ?: ByteArray(0)
        override fun audioStop() {
            runCatching { core?.streamAudioStop() }
        }

        // Player 1 is always this device's own (the on-screen controller), whatever controllers are connected.
        override fun portsInUse(): Set<Int> = (listOf(0) + ports.players().map { it.second }).toSet()

        override fun writeInput(pad: StreamPacket.Input) {
            input?.write(
                pad.port, pad.bits, pad.lx, pad.ly, pad.rx, pad.ry, pad.l2, pad.r2,
                pad.pointerX, pad.pointerY, if (pad.pointerFlags != 0) InputChannel.POINTER_DOWN else 0,
            )
        }
    }

    /** The running core, as the link plays through it (ICore.netplayStart and its lines). */
    private val playBridge = object : PlayBridge {
        override fun startHost(players: Int, inputDelay: Int, window: Int): ByteArray? =
            withStateFile { file ->
                val c = core ?: return@withStateFile null
                val started = ParcelFileDescriptor.open(
                    file, ParcelFileDescriptor.MODE_WRITE_ONLY or ParcelFileDescriptor.MODE_TRUNCATE,
                ).use { c.netplayStart(players, 0, inputDelay, window, it, true) }
                if (started && file.length() > 0) file.readBytes() else null
            }

        override fun startGuest(players: Int, inputDelay: Int, window: Int, state: ByteArray): Boolean =
            withStateFile { file ->
                val c = core ?: return@withStateFile false
                file.writeBytes(state)
                ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
                    .use { c.netplayStart(players, 1, inputDelay, window, it, false) }
            }

        override fun push(lines: String) {
            core?.netplayPush(lines)
        }

        override fun pull(): String = core?.netplayPull().orEmpty()

        // Off the caller's thread: it can be the main one (leaving from the menu).
        override fun stop() {
            val c = core ?: return
            coreThread.execute { runCatching { c.netplayStop() } }
        }

        /** A scratch file in the cache for the state, gone after. */
        private fun <T> withStateFile(use: (File) -> T): T {
            val file = File.createTempFile("netplay", ".state", cacheDir)
            try {
                return use(file)
            } finally {
                file.delete()
            }
        }
    }

    /**
     * The core with its version, the game file's fingerprint and the core's options in effect.
     * On the connection thread (reads the file).
     */
    private fun netIdentity(): NetIdentity {
        val pkg = intent.getStringExtra(EXTRA_PACKAGE)
        val version = pkg?.let { p ->
            runCatching {
                val info = packageManager.getPackageInfo(p, 0)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) info.longVersionCode else @Suppress("DEPRECATION") info.versionCode.toLong()
            }.getOrNull()
        }
        val game = contentResolver.openFileDescriptor(intent.data!!, "r")?.use { pfd ->
            java.io.FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                GameFingerprint.of(ch.size()) { at, n ->
                    val buf = java.nio.ByteBuffer.allocate(n)
                    var pos = at
                    while (buf.hasRemaining()) {
                        val r = ch.read(buf, pos)
                        if (r <= 0) break
                        pos += r
                    }
                    buf.array().copyOf(buf.position())
                }
            }
        } ?: throw IOException("can't read the game")
        // The options as the core reports them now (API 5), for the other side to compare with.
        // None when the core can't say: nothing is compared then.
        val options = core?.takeIf { apiVersion >= 5 }?.let { c ->
            runCatching { CoreOption.parse(c.options).map { it.key to it.value } }.getOrNull()
        }.orEmpty()
        return NetIdentity("$coreKey@${version ?: 0}", game, Build.MODEL, options)
    }
    private lateinit var banner: TextView
    private val bannerQueue = ArrayDeque<String>()
    private var bannerShowing = false

    // ---- FPS counter (API 7): reads the core's counters every second ----
    private lateinit var fpsView: TextView
    private val fpsMeter = FpsMeter()
    private val fpsHandler = Handler(Looper.getMainLooper())
    private var showFps = false
    /** One read at a time in the [coreThread] queue. */
    private var fpsPending = false
    private val fpsTick = object : Runnable {
        override fun run() {
            pollFps()
            fpsHandler.postDelayed(this, 1000)
        }
    }
    /** Core contract version: 4 has reset, 5 lists the options. */
    @Volatile private var apiVersion = 0
    /** The core: the downloaded one, or the plugin's package/service. */
    private val coreKey by lazy {
        SaveStates.coreKey(intent.getStringExtra(EXTRA_RUNTIME), intent.getStringExtra(EXTRA_PACKAGE), intent.getStringExtra(EXTRA_SERVICE))
    }
    /** The game's last screen, copied when the menu opens: slot thumbnail and screenshot. */
    @Volatile private var lastFrame: Bitmap? = null
    /** The last save or load, for undo. */
    private var undo by mutableStateOf<SaveStates.Undo?>(null)
    /** Leaving: the auto state is being saved. */
    private var leaving = false
    private val states by lazy { SaveStates(java.io.File(filesDir, "states"), intent.data.toString(), coreKey) }
    private val coreOptions by lazy { CoreOptionStore(this, coreKey) }
    /** The game (same id as the library: the ROM's address). */
    private val gameId by lazy { intent.data.toString() }
    /** Core options for this game only, on top of [coreOptions]. */
    private val gameCoreOptions by lazy { CoreOptionStore(this, coreKey, gameId) }
    private val appSettings by lazy { AppSettings(this) }
    /**
     * What the device profile sets for this core and console, read once per game. Empty with
     * the Settings switch off or a third-party plugin core. Never saved in [coreOptions].
     */
    private val deviceProfile: Map<String, String> by lazy {
        val core = ProfileCores.id(intent.getStringExtra(EXTRA_RUNTIME), intent.getStringExtra(EXTRA_PACKAGE))
        if (!appSettings.autoProfile || core == null) return@lazy emptyMap()
        val profile = ProfileResolver.resolve(readProfileRules(this), readDeviceInfo(this), core, intent.getStringExtra(EXTRA_CONSOLE).orEmpty())
        // In the log, so a problem report shows what this game got.
        Log.i(TAG, "device profile: ${profile.tier}, " + profile.settings.entries.joinToString { (k, s) -> "${s.rule} ($k=${s.value})" }.ifEmpty { "no rules" })
        profile.options
    }

    /** The levels of this game's core options, as they are saved now. */
    private fun coreLayers() = CoreOptionLayers(deviceProfile, coreOptions.saved(), gameCoreOptions.saved())
    private val touchSettings by lazy { TouchSettings(this) }
    private val padMapping by lazy {
        PadMapping(this, intent.getStringExtra(EXTRA_CONSOLE)?.takeIf { it.isNotEmpty() }, gameId)
    }
    /** Where the controller page is editing. */
    private var padScope = PadMapping.Scope.ALL
    /** keyCode -> physical controller bit ([PadMapping]). */
    private var keyMap: Map<Int, Int> = PadMapping.DEFAULT

    /** Written only on the main thread. */
    private var input: InputChannel? = null
    /** Each physical controller on a player, with what it presses. */
    private val ports = PadPorts()
    /** On-screen controller: player 1's, buttons added to theirs, sticks replacing the physical ones while in use. */
    private var touch = TouchTracker.Output()
    /** Select hotkeys ([AppSettings.hotkeys]). */
    private var hotkeysOn = true
    /** Hotkeys pressed (controller, key): releasing the key undoes the hold ones. */
    private val heldHotkeys = HashMap<Pair<Int, Int>, Hotkey>()

    /** Controller disconnected: its slot becomes free. */
    private val deviceListener = object : InputManager.InputDeviceListener {
        override fun onInputDeviceAdded(deviceId: Int) = Unit
        override fun onInputDeviceChanged(deviceId: Int) = Unit
        override fun onInputDeviceRemoved(deviceId: Int) {
            val port = ports.assigned(deviceId) ?: return
            ports.forget(deviceId)
            sendInput(port)
            syncPlayers()
        }
    }

    // ---- Gyro aiming: added to the right stick ----
    private var aimPrefs = AimPrefs()
    private val sensors by lazy { getSystemService(SENSOR_SERVICE) as SensorManager }
    private var gyroListening = false
    private var gyroX = 0f
    private var gyroY = 0f
    private val gyroListener = object : SensorEventListener {
        override fun onSensorChanged(e: SensorEvent) {
            val (sx, sy) = screenAxes(e.values[0], e.values[1])
            // rad/s around the screen axes. Turning the device to the left (around
            // the vertical axis) looks left; tilting the top backward
            // looks up. Below GYRO_NOISE it's a steady hand.
            fun rate(v: Float) = if (kotlin.math.abs(v) < GYRO_NOISE) 0f else v * aimPrefs.gyroSensitivity
            val (x, y) = AimCurve.shape(-rate(sy), -rate(sx), aimPrefs.antiDeadzone)
            gyroX = x
            gyroY = if (aimPrefs.invertY) -y else y
            sendInput()
        }

        override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
    }

    // ---- Tilt to steer: gravity on the screen's X axis becomes the left stick ----
    private var tiltListening = false
    private var tiltX = 0f
    private val tiltListener = object : SensorEventListener {
        override fun onSensorChanged(e: SensorEvent) {
            // m/s² on the screen's X axis: steering right like a wheel lowers the
            // right edge, and the X axis (which points to it) measures negative gravity.
            val (sx, _) = screenAxes(e.values[0], e.values[1])
            val v = -sx / TILT_FULL
            tiltX = if (kotlin.math.abs(v) < TILT_DEADZONE) 0f else v.coerceIn(-1f, 1f)
            sendInput()
        }

        override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
    }

    // ---- Wii Remote: how this game holds it, and the phone's motion as its own ----
    private val isWii by lazy { intent.getStringExtra(EXTRA_CONSOLE) == "wii" }
    private val wiiRemotes by lazy { WiiRemoteStore(this) }
    /** This game's remote, known on the core thread (it reads the disc id) before the load. */
    @Volatile private var wiiRemote = WiiRemote.UPRIGHT
    @Volatile private var wiiReady = false
    private val wiiMotion = WiiMotion()
    private var motionListening = false
    private val motionListener = object : SensorEventListener {
        override fun onSensorChanged(e: SensorEvent) {
            val (x, y) = screenAxes(e.values[0], e.values[1])
            val z = e.values[2]
            val changed = when (e.sensor.type) {
                Sensor.TYPE_ACCELEROMETER -> wiiMotion.onAccel(x, y, z)
                Sensor.TYPE_GYROSCOPE -> wiiMotion.onGyro(x, y, z)
                else -> false
            }
            if (!changed) return
            val a = wiiMotion.accel
            val g = wiiMotion.gyro
            input?.writeMotion(0, a[0], a[1], a[2], g[0], g[1], g[2])
        }

        override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
    }

    private val deathRecipient = IBinder.DeathRecipient { runOnUiThread { fail(getString(R.string.core_crashed)) } }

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
            holder.addCallback(this@GameActivity)
            isFocusable = true
            isFocusableInTouchMode = true
        }
        touchControls = TouchControlsView(this).apply {
            console = intent.getStringExtra(EXTRA_CONSOLE).orEmpty()
            onChange = { out ->
                val was = touch.actions
                touch = out
                if (out.actions != was) touchActions(was, out.actions)
                sendInput()
            }
            extrasFor = touchSettings::extras
            size = touchSettings.size
            fade = touchSettings.fade
            onMenu = { openMenu() }
            aimPrefs = touchSettings.aim
            aim = aimPrefs
            modesFor = touchSettings::modes
            pointer = touchSettings.pointer(console)
            onModesChange = touchSettings::saveModes
            modeLabels = listOf(
                getString(R.string.edit_turbo),
                getString(R.string.edit_toggle),
                getString(R.string.edit_aim),
                getString(R.string.edit_hide),
            )
            haptics = touchSettings.haptics
            alpha = touchSettings.opacity
            editsFor = { c, portrait -> touchSettings.edits(c, portrait, gameId) }
            editLabels = listOf(
                getString(R.string.edit_smaller),
                getString(R.string.edit_bigger),
                getString(R.string.edit_grid),
                getString(R.string.edit_restore),
                getString(R.string.edit_done),
            )
            onEditDone = { portrait, edits ->
                touchSettings.saveEdits(console, portrait, edits, gameId)
                // Back to the options, with the game still paused.
                menuView.visibility = View.VISIBLE
            }
            // With a physical controller connected, the on-screen one starts hidden; it comes back on the first touch.
            visibility = if (appSettings.autoHideTouch && hasGamepad()) View.GONE else View.VISIBLE
        }
        menuView = ComposeView(this).apply {
            visibility = View.GONE
            setContent {
                AnyConsoleTheme(ThemeStore.get(this@GameActivity).state.value.active) {
                    if (menuOpen) {
                        GameMenu(
                            page = menuPage,
                            slots = slots,
                            canReset = apiVersion >= 4,
                            touchVisible = touchShown,
                            options = options,
                            pad = pad,
                            actions = menuActions,
                            confirm = confirm,
                            discs = discs,
                            undo = undo,
                            cheatsAvailable = apiVersion >= 7,
                            cheats = cheats,
                            extras = extras,
                            cheevosAvailable = cheevosOn,
                            achievements = achievements,
                            netplay = NetplayState(
                                netState,
                                netPrefs.getString(NET_LAST, null).orEmpty(),
                                netIsHost,
                                apiVersion >= 9,
                                streamState,
                                canStream = apiVersion >= 9,
                            ),
                        )
                    }
                }
            }
        }
        fpsView = fpsOverlay()
        showFps = appSettings.showFps
        updateFpsView()
        banner = bannerOverlay()
        netBadge = netBadgeOverlay()
        setContentView(
            FrameLayout(this).apply {
                addView(surfaceView)
                addView(fpsView)
                addView(netBadge)
                addView(banner)
                addView(touchControls)
                addView(menuView)
            },
        )
        fpsHandler.postDelayed(fpsTick, 1000)
        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() = if (menuOpen) menuBack() else openMenu()
            },
        )
        surfaceView.requestFocus()

        keyMap = padMapping.map()
        hotkeysOn = appSettings.hotkeys
        getSystemService(InputManager::class.java)?.registerInputDeviceListener(deviceListener, null)
        input = InputChannel.create()
        if (input == null) Log.e(TAG, "Não foi possível criar o canal de input")

        val pkg = intent.getStringExtra(EXTRA_PACKAGE)
        val service = intent.getStringExtra(EXTRA_SERVICE)
        if (pkg == null || service == null || intent.data == null) {
            finish()
            return
        }
        bound = bindService(
            Intent(ICore.ACTION).setComponent(ComponentName(pkg, service)),
            this,
            BIND_AUTO_CREATE,
        )
        if (!bound) fail(getString(R.string.error_bind))
    }

    override fun onStop() {
        super.onStop()
        // Went to the background: the system may kill the app there, so save where it stopped now.
        val c = core
        if (c != null && !isFinishing && !leaving && !isChangingConfigurations) coreThread.execute { saveAuto(c) }
    }

    override fun onPause() {
        touchControls.release()
        // Comes back to the game paused, with the menu open.
        if (core != null && !isFinishing) openMenu()
        updateLive()
        super.onPause()
    }

    // ---- Game menu ----

    /** Pauses (the core without a Surface stops emulating and mutes the audio) and shows the menu. */
    private fun openMenu() {
        if (menuOpen || core == null) return
        touchControls.release()
        stopHotkeyHolds()
        ports.releaseAll()
        sendAll()
        menuOpen = true
        menuPage = MenuPage.MAIN
        confirm = null
        // The game pauses: the paused time doesn't count in the next reading.
        fpsMeter.reset()
        grabFrame()
        updateLive()
        slots = states.slots()
        if (apiVersion >= 7) {
            onCore { c ->
                val d = Discs.parse(c.discs)
                runOnUiThread { discs = d }
            }
        }
        touchShown = touchControls.visibility == View.VISIBLE
        menuView.visibility = View.VISIBLE
        onCore { it.setSurface(null) }
    }

    private fun closeMenu() {
        if (!menuOpen) return
        touchControls.finishEditing()
        pad = pad.copy(capturing = null)
        confirm = null
        menuOpen = false
        updateLive()
        menuView.visibility = View.GONE
        surfaceView.requestFocus()
        val s = surface
        if (s != null) onCore { it.setSurface(s) }
    }

    /** Back in the menu: from the options page to the main one; from the main one to the game. */
    private fun menuBack() {
        when {
            confirm != null -> confirm = null
            touchControls.editing -> touchControls.finishEditing()
            pad.capturing != null -> pad = pad.copy(capturing = null)
            menuPage == MenuPage.PAD || menuPage == MenuPage.EXTRAS -> menuPage = MenuPage.OPTIONS
            menuPage != MenuPage.MAIN -> menuPage = MenuPage.MAIN
            else -> closeMenu()
        }
    }

    /** Rewind while the button (on screen, or the controller hotkey) is held. */
    private var rewinding = false

    private fun setRewinding(on: Boolean) {
        if (on == rewinding || apiVersion < 7 || !appSettings.rewind || hardcore) return
        rewinding = on
        val value = on.toString()
        onCore { it.setOption(ICore.OPTION_REWINDING, value) }
    }

    /** Copies the game screen (before the menu takes the Surface from the core); then calls [then], whether it copied or not. */
    private fun grabFrame(then: (() -> Unit)? = null) {
        val w = surfaceView.width
        val h = surfaceView.height
        if (w <= 0 || h <= 0 || surface == null) return run { then?.invoke() }
        val bitmap = runCatching { Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888) }.getOrNull()
            ?: return run { then?.invoke() }
        runCatching {
            PixelCopy.request(surfaceView, bitmap, { result ->
                if (result == PixelCopy.SUCCESS) {
                    lastFrame?.takeIf { it !== bitmap }?.recycle()
                    lastFrame = bitmap
                } else {
                    bitmap.recycle()
                }
                then?.invoke()
            }, fpsHandler)
        }.onFailure {
            bitmap.recycle()
            then?.invoke()
        }
    }

    /** On-screen fast-forward and rewind buttons: pressed or released. */
    private fun touchActions(was: Int, now: Int) {
        val changed = was xor now
        if (changed and TouchLayout.ACTION_FAST != 0) setFastForward(now and TouchLayout.ACTION_FAST != 0)
        if (changed and TouchLayout.ACTION_REWIND != 0) setRewinding(now and TouchLayout.ACTION_REWIND != 0)
    }

    /** The action buttons the screen shows: they need API 7 (and rewind needs the option on). */
    private fun updateTouchActions() {
        touchControls.actions = if (apiVersion < 7) {
            0
        } else {
            TouchLayout.ACTION_FAST or (if (appSettings.rewind && !hardcore) TouchLayout.ACTION_REWIND else 0)
        }
    }

    private fun extrasState(): ExtrasState {
        val console = touchControls.console
        return ExtrasState(
            list = touchSettings.extras(console).map { TouchLayout.comboLabel(console, it) to it },
            buttons = TouchLayout.buttons(console),
        )
    }

    // ---- Controller hotkeys (Select + button) ----

    private fun hotkeyDown(hotkey: Hotkey) {
        when (hotkey) {
            Hotkey.FAST_FORWARD -> setFastForward(true)
            Hotkey.REWIND -> setRewinding(true)
            Hotkey.QUICK_SAVE -> grabFrame { menuActions.saveNow(0) }
            Hotkey.QUICK_LOAD -> menuActions.loadNow(0)
            Hotkey.MENU -> openMenu()
        }
    }

    private fun hotkeyUp(hotkey: Hotkey) {
        when (hotkey) {
            Hotkey.FAST_FORWARD -> setFastForward(false)
            Hotkey.REWIND -> setRewinding(false)
            else -> Unit
        }
    }

    /** Releases fast-forward and rewind (menu opening); releasing the key afterwards does nothing. */
    private fun stopHotkeyHolds() {
        setFastForward(false)
        setRewinding(false)
    }

    private var fastForward = false

    /** When the controller's fast-forward key turned it on, or 0 if that press didn't. */
    private var fastKeyOnAt = 0L

    /** The controller's fast-forward key ([PadMapping.FAST_FORWARD]): a press turns it on or off. */
    private fun fastKeyDown(t: Long) {
        if (fastForward) {
            setFastForward(false)
            fastKeyOnAt = 0L
        } else {
            setFastForward(true)
            fastKeyOnAt = t
        }
    }

    /** Held for longer than a tap: it only lasted while held. */
    private fun fastKeyUp(t: Long) {
        if (fastKeyOnAt != 0L && t - fastKeyOnAt >= FAST_KEY_HOLD_MS) setFastForward(false)
        fastKeyOnAt = 0L
    }

    /** Fast-forward while the hotkey is held; releasing goes back to the speed chosen in the menu. */
    private fun setFastForward(on: Boolean) {
        if (on == fastForward || apiVersion < 7) return
        fastForward = on
        val value = (if (on) maxOf(FAST_FORWARD_SPEED, speed) else speed).toString()
        onCore { it.setOption(ICore.OPTION_SPEED, value) }
    }

    /** Saves the auto state (continue where you left off). On the core thread. */
    private fun saveAuto(c: ICore) {
        if (!appSettings.autoSave) return
        try {
            if (states.saveAuto(c, apiVersion)) lastFrame?.let { runCatching { states.saveThumb(null, it) } }
        } catch (e: IOException) {
            Log.w(TAG, "Não salvou o estado automático", e)
        }
    }

    /** Screenshot in Pictures/AnyConsole. */
    private fun saveScreenshot(frame: Bitmap) {
        val name = (displayName(intent.data!!)?.substringBeforeLast('.') ?: "AnyConsole") +
            " " + java.text.SimpleDateFormat("yyyy-MM-dd HH.mm.ss", java.util.Locale.ROOT).format(java.util.Date())
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, "$name.png")
            put(MediaStore.Images.Media.MIME_TYPE, "image/png")
            put(MediaStore.Images.Media.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/AnyConsole")
            put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        val uri = contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: throw IOException("sem lugar")
        try {
            contentResolver.openOutputStream(uri)?.use { frame.compress(Bitmap.CompressFormat.PNG, 100, it) } ?: throw IOException("sem saída")
            values.clear()
            values.put(MediaStore.Images.Media.IS_PENDING, 0)
            contentResolver.update(uri, values, null, null)
        } catch (e: IOException) {
            contentResolver.delete(uri, null, null)
            throw e
        }
    }

    /** Stores the game's cheats and sends the enabled ones to the core. */
    private fun applyCheats(list: List<Cheat>) {
        cheatStore.save(list)
        cheats = cheats.copy(list = list)
        val codes = Cheats.codes(list).toTypedArray()
        onCore { c ->
            val ok = c.setCheats(codes)
            cheatsSupported = ok
            runOnUiThread { cheats = cheats.copy(supported = ok) }
        }
    }

    /**
     * Asks the core for the option list (API 5) and shows it; it comes after the changes queued
     * before it. With [changed], an online connection also gets it, as the core took the values,
     * for the other device to compare.
     */
    private fun refreshCoreOptions(changed: Boolean = false) {
        options = options.copy(coreLayers = coreLayers())
        if (apiVersion < 5) {
            options = options.copy(core = emptyList(), coreTooOld = true)
            return
        }
        val link = net.takeIf { changed }
        onCore { c ->
            val list = CoreOption.parse(c.options)
            // On the core's thread; the link writes to the socket on one of its own.
            link?.updateOptions(list.map { it.key to it.value })
            runOnUiThread { options = options.copy(core = list, coreTooOld = false) }
        }
    }

    /** Changes video for all games or just this one ([OptionsState.perGame]) and applies it right away. */
    private fun setView(view: GameView) {
        if (options.perGame) {
            val o = appSettings.overrides(gameId)
            appSettings.setOverrides(gameId, GameOverrides(view.scale, view.sharp, o.sound, view.aspect, view.zoom, view.align, view.effect))
        } else {
            // Audio is left out: it takes effect from the next game.
            appSettings.view = view.copy(sound = appSettings.view.sound)
        }
        options = options.copy(view = view)
        onCore { applyView(it, view) }
    }

    /** Video only: audio takes effect from the next game. */
    private fun applyView(c: ICore, view: GameView) {
        if (apiVersion < 2) return
        for ((key, value) in view.options()) if (key != ICore.OPTION_AUDIO) c.setOption(key, value)
    }

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()

    // ---- Achievements ----

    /** Starts fetching the achievement requests and notices from the core. */
    private fun startCheevos(c: ICore) {
        if (isFinishing || isDestroyed) return
        cheevos?.stop()
        cheevos = CheevosSession(c, ::onCheevosEvent).also { it.start() }
        updateTouchActions()
    }

    private fun onCheevosEvent(e: Cheevos.Event) {
        val text = when (e.kind) {
            Cheevos.Kind.UNLOCKED -> getString(R.string.cheevos_unlocked, e.title, e.points) +
                if (e.description.isNotEmpty()) "\n" + e.description else ""
            Cheevos.Kind.GAME_LOADED -> {
                val s = Cheevos.parseSummary(e.extra)
                if (s == null || s[1] == 0) {
                    getString(R.string.cheevos_game_none, e.title)
                } else {
                    cheevosOn = true
                    getString(R.string.cheevos_game, e.title, s[0], s[1]) +
                        if (hardcore) getString(R.string.cheevos_hardcore_tag) else ""
                }
            }
            Cheevos.Kind.LOAD_FAILED -> getString(R.string.cheevos_failed, e.description.ifEmpty { getString(R.string.cheevos_failed_generic) })
            Cheevos.Kind.SERVER_ERROR -> getString(R.string.cheevos_failed, e.description.ifEmpty { e.title })
            Cheevos.Kind.COMPLETED -> getString(R.string.cheevos_completed, e.title)
            Cheevos.Kind.LB_STARTED -> getString(R.string.cheevos_lb_started, e.title)
            Cheevos.Kind.LB_FAILED -> getString(R.string.cheevos_lb_failed, e.title)
            Cheevos.Kind.LB_SUBMITTED -> getString(R.string.cheevos_lb_submitted, e.title, e.extra)
            Cheevos.Kind.DISCONNECTED -> getString(R.string.cheevos_disconnected)
            Cheevos.Kind.RECONNECTED -> getString(R.string.cheevos_reconnected)
            Cheevos.Kind.CHALLENGE_SHOW -> getString(R.string.cheevos_challenge, e.title)
            // Progress changes a lot: it only shows when the banner is free, no queue.
            Cheevos.Kind.PROGRESS -> {
                if (!bannerShowing && e.extra.isNotEmpty()) showBanner(getString(R.string.cheevos_progress, e.title, e.extra), PROGRESS_MS)
                null
            }
            else -> null
        } ?: return
        bannerQueue.addLast(text)
        if (!bannerShowing) nextBanner()
    }

    private fun nextBanner() {
        val text = bannerQueue.removeFirstOrNull()
        if (text == null) {
            bannerShowing = false
            banner.visibility = View.GONE
            return
        }
        showBanner(text, BANNER_MS)
    }

    private fun showBanner(text: String, ms: Long) {
        bannerShowing = true
        banner.text = text
        banner.visibility = View.VISIBLE
        fpsHandler.removeCallbacks(bannerDone)
        fpsHandler.postDelayed(bannerDone, ms)
    }

    private val bannerDone = Runnable { nextBanner() }

    /** Achievement notice banner: top center; doesn't take touches. */
    private fun bannerOverlay(): TextView {
        val density = resources.displayMetrics.density
        val margin = (12 * density).toInt()
        return TextView(this).apply {
            visibility = View.GONE
            setTextColor(Color.WHITE)
            textSize = 14f
            gravity = Gravity.CENTER
            maxWidth = (420 * density).toInt()
            setPadding((14 * density).toInt(), (8 * density).toInt(), (14 * density).toInt(), (8 * density).toInt())
            background = GradientDrawable().apply {
                setColor(Color.argb(200, 0, 0, 0))
                cornerRadius = 10 * density
            }
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP or Gravity.CENTER_HORIZONTAL,
            ).apply { setMargins(margin, margin, margin, margin) }
            ViewCompat.setOnApplyWindowInsetsListener(this) { v, insets ->
                val cut = insets.getInsets(WindowInsetsCompat.Type.displayCutout())
                (v.layoutParams as FrameLayout.LayoutParams).setMargins(margin, cut.top + margin, margin, margin)
                v.requestLayout()
                insets
            }
        }
    }

    /** Blocked in hardcore mode: shows a notice and returns true. */
    private fun blockedByHardcore(): Boolean {
        if (hardcore) toast(getString(R.string.cheevos_hardcore_blocked))
        return hardcore
    }

    /** Small text in the top corner, clear of the camera cutout; doesn't take touches. */
    private fun fpsOverlay(): TextView {
        val density = resources.displayMetrics.density
        val margin = (8 * density).toInt()
        return TextView(this).apply {
            setTextColor(Color.WHITE)
            textSize = 12f
            typeface = Typeface.MONOSPACE
            setPadding((6 * density).toInt(), (2 * density).toInt(), (6 * density).toInt(), (2 * density).toInt())
            background = GradientDrawable().apply {
                setColor(Color.argb(140, 0, 0, 0))
                cornerRadius = 4 * density
            }
            layoutParams = FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP or Gravity.START,
            ).apply { setMargins(margin, margin, margin, margin) }
            ViewCompat.setOnApplyWindowInsetsListener(this) { v, insets ->
                val cut = insets.getInsets(WindowInsetsCompat.Type.displayCutout())
                // In landscape the on-screen controller's L and R sit in the top corners: the text goes below them.
                val landscape = v.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
                val top = if (landscape) (FPS_BELOW_SHOULDERS_DP * density).toInt() else margin
                (v.layoutParams as FrameLayout.LayoutParams).setMargins(cut.left + margin, cut.top + top, margin, margin)
                v.requestLayout()
                insets
            }
        }
    }

    /** What the physical controller page shows. */
    private fun padState(capturing: Int? = null) = PadState(
        map = padMapping.map(padScope),
        capturing = capturing,
        scope = padScope,
        scopes = padMapping.scopes(),
        hotkeys = hotkeysOn,
        players = (0 until InputChannel.PORTS).map { port ->
            ports.deviceAt(port)?.let { id -> InputDevice.getDevice(id)?.name ?: getString(R.string.pad_none) }
        },
    )

    /** Controllers changed players: vibration follows. */
    private fun syncPlayers() {
        rumble.pads = IntArray(InputChannel.PORTS) { ports.deviceAt(it) ?: -1 }
        if (menuOpen && menuPage == MenuPage.PAD) pad = padState(pad.capturing)
        // A controller became player 1 (or left): the phone's motion goes off (or back on).
        updateMotion()
    }

    /** Gyro and vibration: only with the game running. */
    private fun updateLive() {
        updateGyro()
        if (!menuOpen && !isFinishing && core != null && appSettings.rumble) rumble.start() else rumble.stop()
    }

    /** Gyro and tilt only listen with the option on and the game running. */
    private fun updateGyro() {
        updateTilt()
        updateMotion()
        val want = aimPrefs.gyro && !menuOpen && !isFinishing && core != null
        if (want == gyroListening) return
        if (want) {
            val gyro = sensors.getDefaultSensor(Sensor.TYPE_GYROSCOPE) ?: return
            gyroListening = sensors.registerListener(gyroListener, gyro, SensorManager.SENSOR_DELAY_GAME)
        } else {
            sensors.unregisterListener(gyroListener)
            gyroListening = false
            gyroX = 0f
            gyroY = 0f
            sendInput()
        }
    }

    private fun updateTilt() {
        val want = aimPrefs.tilt && !menuOpen && !isFinishing && core != null
        if (want == tiltListening) return
        if (want) {
            val sensor = sensors.getDefaultSensor(Sensor.TYPE_GRAVITY)
                ?: sensors.getDefaultSensor(Sensor.TYPE_ACCELEROMETER)
                ?: return
            tiltListening = sensors.registerListener(tiltListener, sensor, SensorManager.SENSOR_DELAY_GAME)
        } else {
            sensors.unregisterListener(tiltListener)
            tiltListening = false
            tiltX = 0f
            sendInput()
        }
    }

    /**
     * Wii: the accelerometer and gyroscope go to the core as the remote's, with
     * the game running. Each start sets the pose at rest again ([WiiMotion]).
     */
    private fun updateMotion() {
        if (isWii && wiiReady) {
            val on = phoneMoves
            if (on != motionSent) {
                motionSent = on
                onCore { it.setOption(ICore.OPTION_MOTION, if (on) "on" else "off") }
            }
        }
        val want = isWii && wiiReady && phoneMoves && wiiRemote.takesMotion && !menuOpen && !isFinishing && core != null
        if (want == motionListening) return
        if (want) {
            val accel = sensors.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) ?: return
            wiiMotion.sideways = wiiRemote == WiiRemote.SIDEWAYS
            wiiMotion.reset()
            motionListening = sensors.registerListener(motionListener, accel, SensorManager.SENSOR_DELAY_GAME)
            sensors.getDefaultSensor(Sensor.TYPE_GYROSCOPE)?.let {
                sensors.registerListener(motionListener, it, SensorManager.SENSOR_DELAY_GAME)
            }
        } else {
            sensors.unregisterListener(motionListener)
            motionListening = false
        }
    }

    /**
     * The phone moves the remote only while no controller plays player 1: with
     * a gamepad in the hands the phone's own motion is noise, and the core then
     * tilts the remote with the left stick instead.
     */
    private val phoneMoves: Boolean get() = wiiRemotes.motion && ports.deviceAt(0) == null
    /** The motion option the core has (null: not sent yet). */
    @Volatile private var motionSent: Boolean? = null

    /** First bytes of the disc image: the game id picks how the remote is held by default. */
    private fun readDiscId(rom: Uri): String? = runCatching {
        contentResolver.openInputStream(rom)?.use { s ->
            val head = ByteArray(WiiRemote.HEAD_SIZE)
            var n = 0
            while (n < head.size) {
                val r = s.read(head, n, head.size - n)
                if (r < 0) break
                n += r
            }
            WiiRemote.discId(head.copyOf(n))
        }
    }.getOrNull()

    /** The device's X and Y axes mapped to the screen axes (X right, Y up), by rotation. */
    private fun screenAxes(x: Float, y: Float): Pair<Float, Float> {
        val rotation = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            display?.rotation ?: Surface.ROTATION_0
        } else {
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay.rotation
        }
        return when (rotation) {
            Surface.ROTATION_90 -> -y to x
            Surface.ROTATION_180 -> -x to -y
            Surface.ROTATION_270 -> y to -x
            else -> x to y
        }
    }

    private fun updateFpsView() {
        fpsView.visibility = if (showFps) View.VISIBLE else View.GONE
        fpsView.text = "…"
        fpsMeter.reset()
    }

    /** Reads the core's counters (API 7 only, with the game running) and updates the text. */
    private fun pollFps() {
        if (!showFps || menuOpen || apiVersion < 7 || fpsPending || core == null) return
        fpsPending = true
        onCore { c ->
            val json = try {
                c.stats
            } finally {
                runOnUiThread { fpsPending = false }
            }
            runOnUiThread {
                if (menuOpen || !showFps) return@runOnUiThread
                fpsMeter.update(json, SystemClock.elapsedRealtimeNanos())?.let { r ->
                    fpsView.text = if (appSettings.fpsDetail) {
                        listOfNotNull(r.label(), r.timing(getString(R.string.fps_worst)), batteryLine()).joinToString("\n")
                    } else {
                        r.label()
                    }
                }
            }
        }
    }

    /** "38,5 °C · 85% · quente": battery and, if heating up, the system's warning. */
    private fun batteryLine(): String? {
        val b = runCatching { registerReceiver(null, android.content.IntentFilter(Intent.ACTION_BATTERY_CHANGED)) }.getOrNull()
            ?: return null
        val parts = ArrayList<String>()
        val temp = b.getIntExtra(android.os.BatteryManager.EXTRA_TEMPERATURE, Int.MIN_VALUE)
        if (temp != Int.MIN_VALUE) parts += java.text.DecimalFormat("0.0").format(temp / 10.0) + " °C"
        val level = b.getIntExtra(android.os.BatteryManager.EXTRA_LEVEL, -1)
        val scale = b.getIntExtra(android.os.BatteryManager.EXTRA_SCALE, -1)
        if (level >= 0 && scale > 0) parts += "${level * 100 / scale}%"
        if (Build.VERSION.SDK_INT >= 29) {
            val status = getSystemService(android.os.PowerManager::class.java)?.currentThermalStatus ?: 0
            if (status >= android.os.PowerManager.THERMAL_STATUS_MODERATE) parts += getString(R.string.fps_hot)
        }
        return parts.takeIf { it.isNotEmpty() }?.joinToString(" · ")
    }

    private val menuActions = object : GameMenuActions {
        override fun resume() = closeMenu()

        override fun save(slot: Int) {
            val at = slots.getOrNull(slot)?.savedAt
            if (at != null) confirm = SlotConfirm(slot, load = false, savedAt = at) else saveNow(slot)
        }

        override fun load(slot: Int) {
            if (blockedByHardcore()) return
            val at = slots.getOrNull(slot)?.savedAt ?: return
            confirm = SlotConfirm(slot, load = true, savedAt = at)
        }

        override fun confirmSlot() {
            val c = confirm ?: return
            confirm = null
            if (c.load) loadNow(c.slot) else saveNow(c.slot)
        }

        override fun cancelConfirm() {
            confirm = null
        }

        override fun setAim(aim: AimPrefs) {
            touchSettings.aim = aim
            aimPrefs = aim
            touchControls.aim = aim
            options = options.copy(aim = aim)
        }

        override fun cycleTouchSize() {
            touchSettings.size = touchSettings.nextSize()
            touchControls.size = touchSettings.size
            options = options.copy(touchSize = touchSettings.size)
        }

        override fun toggleFade() {
            touchSettings.fade = !touchSettings.fade
            touchControls.fade = touchSettings.fade
            options = options.copy(fade = touchSettings.fade)
        }

        override fun toggleOwnLayout() {
            val on = !touchSettings.ownLayout(gameId)
            touchSettings.setOwnLayout(touchControls.console, gameId, on)
            touchControls.reload()
            options = options.copy(ownLayout = on)
        }

        override fun exportTouch() {
            runCatching { exportTouchFile.launch("anyconsole-controle-${touchControls.console}.json") }
        }

        override fun importTouch() {
            runCatching { importTouchFile.launch(arrayOf("application/json", "text/*", "*/*")) }
        }

        override fun openExtras() {
            extras = extrasState()
            menuPage = MenuPage.EXTRAS
        }

        override fun addExtra(bits: Int) {
            if (bits == 0) return
            val console = touchControls.console
            touchSettings.saveExtras(console, touchSettings.extras(console) + bits)
            touchControls.reload()
            extras = extrasState()
        }

        override fun deleteExtra(index: Int) {
            val console = touchControls.console
            val list = touchSettings.extras(console)
            if (index !in list.indices) return
            touchSettings.saveExtras(console, list.filterIndexed { i, _ -> i != index })
            touchControls.reload()
            extras = extrasState()
        }

        override fun openDiscs() {
            menuPage = MenuPage.DISCS
        }

        override fun setDisc(index: Int) = onCore { c ->
            val ok = c.setDisc(index)
            val d = if (ok) Discs.parse(c.discs) else null
            runOnUiThread {
                if (!ok) return@runOnUiThread toast(getString(R.string.discs_failed))
                discs = d
                val name = d?.labels?.getOrNull(index) ?: getString(R.string.discs_n, index + 1)
                toast(getString(R.string.discs_changed, name))
                closeMenu()
            }
        }

        override fun openCheats() {
            if (blockedByHardcore()) return
            cheats = CheatsState(cheatStore.load(), cheatsSupported)
            menuPage = MenuPage.CHEATS
        }

        override fun openCheevos() {
            val session = cheevos ?: return
            achievements = null
            menuPage = MenuPage.CHEEVOS
            coreThread.execute {
                val list = session.list()
                runOnUiThread { achievements = list ?: Cheevos.Achievements(hardcore, emptyList()) }
            }
        }

        override fun toggleCheat(index: Int) {
            val list = cheats.list.toMutableList()
            val cheat = list.getOrNull(index) ?: return
            list[index] = cheat.copy(enabled = !cheat.enabled)
            applyCheats(list)
        }

        override fun deleteCheat(index: Int) {
            if (index !in cheats.list.indices) return
            applyCheats(cheats.list.filterIndexed { i, _ -> i != index })
        }

        override fun addCheat(name: String, code: String) {
            if (code.isBlank()) return
            applyCheats(cheats.list + Cheat(name.trim().ifEmpty { code.trim() }, code.trim()))
        }

        override fun importCheats() {
            runCatching { importCht.launch(arrayOf("*/*")) }
        }

        override fun cycleSpeed() {
            speed = nextSpeed(speed)
            // Hardcore: no slow motion.
            while (hardcore && speed < 1f) speed = nextSpeed(speed)
            options = options.copy(speed = speed)
            val value = speed.toString()
            onCore { it.setOption(ICore.OPTION_SPEED, value) }
        }

        override fun togglePointer() {
            val console = touchControls.console
            val on = !touchSettings.pointer(console)
            touchSettings.setPointer(console, on)
            touchControls.pointer = on
            options = options.copy(pointer = on)
        }

        override fun cycleWiiRemote() {
            val next = wiiRemote.next()
            wiiRemote = next
            wiiRemotes.set(gameId, next)
            options = options.copy(wiiRemote = next)
            val device = next.device.toString()
            onCore { it.setOption(ICore.OPTION_DEVICE, device) }
        }

        override fun toggleWiiMotion() {
            val on = !wiiRemotes.motion
            wiiRemotes.motion = on
            options = options.copy(wiiMotion = on)
            updateMotion()
        }

        override fun toggleRewind() {
            if (blockedByHardcore()) return
            appSettings.rewind = !appSettings.rewind
            options = options.copy(rewind = appSettings.rewind)
            updateTouchActions()
            val on = appSettings.rewind.toString()
            onCore { it.setOption(ICore.OPTION_REWIND, on) }
        }

        override fun openNetplay() {
            menuPage = MenuPage.NETPLAY
        }

        override fun hostNetplay() = startNet(asHost = true) { it.host() }

        override fun joinNetplay(target: String) {
            val (host, port) = LocalAddresses.parseTarget(target) ?: return
            netPrefs.edit().putString(NET_LAST, target.trim()).apply()
            startNet(asHost = false) { it.join(host, port) }
        }

        override fun playNetplay() {
            net?.play()
        }

        override fun stopNetplayGame() {
            net?.stopPlaying()
        }

        override fun startStream() {
            stream?.stop()
            lateinit var host: StreamHost
            host = StreamHost(streamSource) { s -> runOnUiThread { if (stream === host) streamState = s } }
            stream = host
            streamState = StreamState.Idle
            host.start()
        }

        override fun stopStream() {
            stream?.stop()
            stream = null
            streamState = StreamState.Idle
        }

        override fun leaveNetplay() {
            net?.close()
            releaseWifi()
            net = null
            netState = NetState.Idle
            updateNetBadge()
        }

        override fun toggleFastAudio() {
            appSettings.fastAudio = !appSettings.fastAudio
            options = options.copy(fastAudio = appSettings.fastAudio)
            val on = appSettings.fastAudio.toString()
            onCore { it.setOption(ICore.OPTION_FAST_AUDIO, on) }
        }

        override fun cycleRunahead() {
            appSettings.runahead = (appSettings.runahead + 1) % (MAX_RUNAHEAD + 1)
            options = options.copy(runahead = appSettings.runahead)
            val frames = appSettings.runahead.toString()
            onCore { it.setOption(ICore.OPTION_RUNAHEAD, frames) }
        }

        override fun toggleRumble() {
            appSettings.rumble = !appSettings.rumble
            options = options.copy(rumble = appSettings.rumble)
        }

        override fun toggleFps() {
            showFps = !showFps
            appSettings.showFps = showFps
            options = options.copy(fps = showFps)
            updateFpsView()
        }

        override fun toggleFpsDetail() {
            appSettings.fpsDetail = !appSettings.fpsDetail
            options = options.copy(fpsDetail = appSettings.fpsDetail)
            updateFpsView()
        }

        fun saveNow(slot: Int) = onCore { c ->
            val result = try {
                if (states.saveFrom(c, apiVersion, slot)) {
                    lastFrame?.let { runCatching { states.saveThumb(slot, it) } }
                    null
                } else {
                    getString(R.string.menu_state_failed)
                }
            } catch (e: IOException) {
                Log.w(TAG, "Saving state $slot failed", e)
                Failure.of(e).text(this@GameActivity, R.string.menu_state_save_failed)
            }
            runOnUiThread {
                if (result != null) {
                    toast(result)
                    return@runOnUiThread
                }
                undo = SaveStates.Undo.Save(slot)
                slots = states.slots()
                toast(getString(R.string.menu_saved, slot + 1))
                closeMenu()
            }
        }

        fun loadNow(slot: Int) {
            if (blockedByHardcore()) return
            loadSlot(slot)
        }

        private fun loadSlot(slot: Int) = onCore { c ->
            val ok = try {
                states.loadInto(c, apiVersion, slot)
            } catch (e: IOException) {
                false
            }
            runOnUiThread {
                toast(getString(if (ok) R.string.menu_loaded else R.string.menu_state_load_failed, slot + 1))
                if (ok) {
                    undo = SaveStates.Undo.Load
                    closeMenu()
                }
            }
        }

        override fun undo() {
            val what = undo ?: return
            // Undo means loading a state.
            if (blockedByHardcore()) return
            onCore { c ->
                val ok = try {
                    states.undo(c, apiVersion, what)
                } catch (e: IOException) {
                    false
                }
                runOnUiThread {
                    if (!ok) return@runOnUiThread toast(getString(R.string.menu_undo_failed))
                    undo = null
                    slots = states.slots()
                    toast(getString(R.string.menu_undone))
                    if (what == SaveStates.Undo.Load) closeMenu()
                }
            }
        }

        override fun screenshot() {
            val frame = lastFrame ?: return toast(getString(R.string.menu_screenshot_failed))
            Thread {
                val ok = runCatching { saveScreenshot(frame) }.isSuccess
                runOnUiThread { toast(getString(if (ok) R.string.menu_screenshot_saved else R.string.menu_screenshot_failed)) }
            }.start()
        }

        override fun reset() = onCore { c ->
            val ok = c.reset()
            runOnUiThread {
                if (ok) toast(getString(R.string.menu_reset_done))
                closeMenu()
            }
        }

        override fun toggleTouch() {
            touchControls.release()
            touchControls.visibility = if (touchControls.visibility == View.VISIBLE) View.GONE else View.VISIBLE
            touchShown = touchControls.visibility == View.VISIBLE
        }

        override fun exit() {
            if (leaving) return
            leaving = true
            val c = core
            if (c == null || !appSettings.autoSave) return finish()
            // Saves where it stopped before leaving (the core dies along with the screen).
            coreThread.execute {
                saveAuto(c)
                runOnUiThread { finish() }
            }
        }

        override fun openOptions() {
            options = OptionsState(
                opacity = touchSettings.opacity,
                haptics = touchSettings.haptics,
                view = appSettings.viewFor(gameId),
                perGame = !appSettings.overrides(gameId).isEmpty || gameCoreOptions.saved().isNotEmpty(),
                fps = showFps,
                fpsDetail = appSettings.fpsDetail,
                aim = aimPrefs,
                speed = speed,
                fastAudio = appSettings.fastAudio,
                rumble = appSettings.rumble,
                rewind = appSettings.rewind,
                runahead = appSettings.runahead,
                pointer = touchSettings.pointer(touchControls.console),
                wiiRemote = wiiRemote.takeIf { isWii },
                wiiMotion = wiiRemotes.motion,
                touchSize = touchSettings.size,
                fade = touchSettings.fade,
                ownLayout = touchSettings.ownLayout(gameId),
            )
            menuPage = MenuPage.OPTIONS
            refreshCoreOptions()
        }

        override fun back() = menuBack()

        override fun setCoreOption(key: String, value: String) {
            (if (options.perGame) gameCoreOptions else coreOptions).put(key, value)
            // Shows it now; the list comes back from the core with the value it accepted.
            options = options.copy(core = options.core?.map { if (it.key == key) it.copy(value = value) else it })
            onCore { it.setOption(key, value) }
            refreshCoreOptions(changed = true)
        }

        override fun autoCoreOption(key: String) {
            val value = deviceProfile[key] ?: return
            (if (options.perGame) gameCoreOptions else coreOptions).remove(key)
            options = options.copy(core = options.core?.map { if (it.key == key) it.copy(value = value) else it })
            onCore { it.setOption(key, value) }
            refreshCoreOptions(changed = true)
        }

        override fun resetCoreOptions() {
            (if (options.perGame) gameCoreOptions else coreOptions).clear()
            options = options.copy(coreLayers = coreLayers())
            toast(getString(R.string.options_core_reset_done))
        }

        override fun cycleScale() = setView(options.view.copy(scale = options.view.scale.next()))

        override fun toggleSharp() = setView(options.view.copy(sharp = !options.view.sharp))

        override fun setImage(view: GameView) = setView(view)

        override fun setPerGame(perGame: Boolean) {
            if (perGame == options.perGame) return
            if (perGame) {
                options = options.copy(perGame = true)
                return
            }
            // Back to the general options: clears what the game changed and reapplies the general ones.
            val gameKeys = gameCoreOptions.saved().keys
            appSettings.clearOverrides(gameId)
            gameCoreOptions.clear()
            val view = appSettings.view
            options = options.copy(perGame = false, view = view)
            // Without the game's own choices, the profile and the core's choices decide again.
            val global = deviceProfile + coreOptions.saved()
            onCore { c ->
                applyView(c, view)
                for (key in gameKeys) global[key]?.let { c.setOption(key, it) }
            }
            refreshCoreOptions(changed = true)
            toast(getString(R.string.game_restored))
        }

        override fun cycleOpacity() {
            touchSettings.opacity = touchSettings.nextOpacity()
            touchControls.alpha = touchSettings.opacity
            options = options.copy(opacity = touchSettings.opacity)
        }

        override fun editTouch() {
            menuView.visibility = View.GONE
            touchControls.visibility = View.VISIBLE
            touchShown = true
            touchControls.startEditing()
        }

        override fun openPad() {
            padScope = padMapping.scope()
            pad = padState()
            menuPage = MenuPage.PAD
        }

        override fun capturePad(bit: Int) {
            pad = pad.copy(capturing = bit)
        }

        override fun resetPad() {
            padMapping.reset(padScope)
            keyMap = padMapping.map()
            pad = padState()
        }

        override fun cyclePadScope() {
            val all = padMapping.scopes()
            padScope = all[(all.indexOf(padScope) + 1) % all.size]
            pad = padState()
        }

        override fun toggleHotkeys() {
            appSettings.hotkeys = !appSettings.hotkeys
            hotkeysOn = appSettings.hotkeys
            pad = padState()
        }

        override fun resetPlayers() {
            ports.reset()
            sendAll()
            syncPlayers()
            pad = padState()
        }

        override fun toggleHaptics() {
            touchSettings.haptics = !touchSettings.haptics
            touchControls.haptics = touchSettings.haptics
            options = options.copy(haptics = touchSettings.haptics)
        }
    }

    override fun onDestroy() {
        net?.close()
        releaseWifi()
        stream?.stop()
        fpsHandler.removeCallbacks(fpsTick)
        rumble.stop()
        getSystemService(InputManager::class.java)?.unregisterInputDeviceListener(deviceListener)
        sensors.unregisterListener(gyroListener)
        sensors.unregisterListener(tiltListener)
        sensors.unregisterListener(motionListener)
        core?.asBinder()?.unlinkToDeath(deathRecipient, 0)
        core = null
        if (bound) {
            unbindService(this)
            bound = false
        }
        cheevos?.stop()
        cheevos = null
        fpsHandler.removeCallbacks(bannerDone)
        coreThread.shutdown()
        input?.close()
        input = null
        super.onDestroy()
    }

    // ---- Connection to the core ----

    override fun onServiceConnected(name: ComponentName, binder: IBinder) {
        try {
            binder.linkToDeath(deathRecipient, 0)
        } catch (e: RemoteException) {
            fail(getString(R.string.core_crashed))
            return
        }
        val c = ICore.Stub.asInterface(binder)
        core = c
        updateLive()
        val rom = intent.data!!
        val currentSurface = surface
        val inputFd = input?.fileDescriptor()

        coreThread.execute {
            try {
                val version = c.apiVersion
                apiVersion = version
                runOnUiThread { updateTouchActions() }
                if (version > ICore.API_VERSION) {
                    runOnUiThread { fail(getString(R.string.error_api_version, version, ICore.API_VERSION)) }
                    return@execute
                }
                // Downloaded core (GitHub build): tells the app's service which one to load, before anything else.
                intent.getStringExtra(EXTRA_RUNTIME)?.let { c.setOption(ICore.OPTION_RUNTIME_CORE, it) }
                if (version >= 2) {
                    displayName(rom)?.let { c.setOption(ICore.OPTION_ROM_NAME, it) }
                    // Video and audio for this game (an old core ignores it).
                    for ((key, value) in appSettings.viewFor(gameId).options()) c.setOption(key, value)
                    if (version >= 7) {
                        c.setOption(ICore.OPTION_REWIND, appSettings.rewind.toString())
                        c.setOption(ICore.OPTION_RUNAHEAD, appSettings.runahead.toString())
                        c.setOption(ICore.OPTION_FAST_AUDIO, appSettings.fastAudio.toString())
                        // Achievements: the account goes before the load (the core identifies the game during it).
                        val user = cheevosAccount.user
                        val token = cheevosAccount.token
                        if (!user.isNullOrEmpty() && !token.isNullOrEmpty()) {
                            hardcore = cheevosAccount.hardcore
                            val ext = displayName(rom)?.substringAfterLast('.', "")
                            val console = Cheevos.consoleId(intent.getStringExtra(EXTRA_CONSOLE), ext)
                            c.setOption(ICore.OPTION_CHEEVOS_USER, user)
                            c.setOption(ICore.OPTION_CHEEVOS_TOKEN, token)
                            c.setOption(ICore.OPTION_CHEEVOS_HARDCORE, if (hardcore) "on" else "off")
                            c.setOption(ICore.OPTION_CHEEVOS_CONSOLE, console.toString())
                            runOnUiThread { startCheevos(c) }
                        }
                    }
                    // Wii: how this game holds the remote, the phone's motion and the
                    // finger as the pointer (before the user's own core options).
                    if (isWii) {
                        wiiRemote = wiiRemotes.get(gameId, readDiscId(rom))
                        c.setOption(ICore.OPTION_DEVICE, wiiRemote.device.toString())
                        val moves = phoneMoves
                        motionSent = moves
                        c.setOption(ICore.OPTION_MOTION, if (moves) "on" else "off")
                        // The pointer always comes from us: the finger, or the right stick moved like a mouse.
                        c.setOption(DOLPHIN_IR_MODE, "2")
                        c.setOption(DOLPHIN_SIDEWAYS_HOTKEY, "Disabled")
                        wiiReady = true
                        runOnUiThread { updateLive() }
                    }
                    // The device profile, then what the user picked in this core's options, and on
                    // top of that what changed just for this game. All of it wins over the plugin's
                    // defaults; the user's choice wins over the profile.
                    for ((key, value) in coreLayers().merged()) c.setOption(key, value)
                }
                // The GPU driver picked in Settings (null: the system one). Cores that
                // do not load drivers answer false and go on with the system's.
                if (version >= 8) {
                    val vault = GpuDriverVault.get(this)
                    val driver = vault.activeEntry()
                    val zip = driver?.let { runCatching { ParcelFileDescriptor.open(vault.file(it.id), ParcelFileDescriptor.MODE_READ_ONLY) }.getOrNull() }
                    try {
                        c.setGpuDriver(if (zip != null && driver != null) driver.id else "", zip)
                    } catch (e: RuntimeException) {
                        Log.w(TAG, "setGpuDriver", e)
                    } finally {
                        zip?.close()
                    }
                }
                val extras = extraFiles()
                if (extras.isNotEmpty() && version < 3) {
                    runOnUiThread { fail(getString(R.string.error_api_version_multi, version)) }
                    return@execute
                }
                for (extra in extras) {
                    val name = displayName(extra) ?: continue
                    contentResolver.openFileDescriptor(extra, "r")?.use { c.addFile(name, it) }
                }
                val pfd = contentResolver.openFileDescriptor(rom, "r")
                if (pfd == null) {
                    runOnUiThread { fail(getString(R.string.error_rom)) }
                    return@execute
                }
                // Binder duplicates the descriptor for the core process; ours is closed here.
                pfd.use { c.loadGame(it) }
                inputFd?.use { c.setInputChannel(it) }
                // Continue where you left off: the state saved on exit, if there is one.
                if (intent.getBooleanExtra(EXTRA_RESUME, false) && appSettings.autoSave && states.hasAuto()) {
                    if (hardcore) {
                        // Hardcore doesn't load states: the game starts from the beginning.
                        runOnUiThread { toast(getString(R.string.cheevos_resume_hardcore)) }
                    } else {
                        val resumed = runCatching { states.loadAuto(c, version) }.getOrDefault(false)
                        runOnUiThread { toast(getString(if (resumed) R.string.game_resumed else R.string.game_resume_failed)) }
                    }
                }
                if (version >= 7 && !hardcore) {
                    // This game's enabled cheats, after the load (before it the core has no memory).
                    val codes = Cheats.codes(cheatStore.load())
                    if (codes.isNotEmpty()) cheatsSupported = c.setCheats(codes.toTypedArray())
                }
                if (currentSurface != null) c.setSurface(currentSurface)
                // The core only says whether it vibrates after the load.
                runOnUiThread { updateLive() }
            } catch (e: IOException) {
                Log.w(TAG, "Falha ao abrir a ROM $rom", e)
                runOnUiThread { fail(getString(R.string.error_rom)) }
            } catch (e: SecurityException) {
                Log.w(TAG, "Sem permissão pra ROM $rom", e)
                runOnUiThread { fail(getString(R.string.error_rom)) }
            } catch (e: RemoteException) {
                Log.w(TAG, "Core morreu durante a inicialização", e)
                runOnUiThread { fail(getString(R.string.core_crashed)) }
            } catch (e: RuntimeException) {
                // The core refused the game (missing BIOS, no space, format...):
                // the exception crosses binder with the reason.
                Log.w(TAG, "Core não abriu $rom", e)
                runOnUiThread { failWithDialog(Failure.fromCore(e.message).text(this@GameActivity)) }
            } finally {
                inputFd?.close()
            }
        }
    }

    override fun onServiceDisconnected(name: ComponentName) {
        core = null
        fail(getString(R.string.core_crashed))
    }

    override fun onNullBinding(name: ComponentName) {
        fail(getString(R.string.error_bind))
    }

    private fun onCore(block: (ICore) -> Unit) {
        val c = core ?: return
        coreThread.execute {
            try {
                block(c)
            } catch (e: RemoteException) {
                runOnUiThread { fail(getString(R.string.core_crashed)) }
            }
        }
    }

    private fun fail(message: String) {
        if (isFinishing) return
        Toast.makeText(this, message, Toast.LENGTH_LONG).show()
        finish()
    }

    /** Like [fail], but in a dialog: the reason can be long (where to put the BIOS). */
    private fun failWithDialog(message: String) {
        if (isFinishing || isDestroyed) return
        android.app.AlertDialog.Builder(this)
            .setTitle(R.string.error_load_title)
            .setMessage(message)
            .setPositiveButton(android.R.string.ok, null)
            .setOnDismissListener { finish() }
            .show()
    }

    // ---- Surface ----

    override fun surfaceCreated(holder: SurfaceHolder) {
        surface = holder.surface
        // With the menu open the game stays paused: the Surface comes back on close.
        if (!menuOpen) onCore { it.setSurface(holder.surface) }
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        surface = null
        val c = core ?: return
        // The Surface stops being valid when this method returns: wait for the core
        // to release it, with a limit so the UI doesn't hang if it doesn't respond.
        try {
            coreThread.submit { c.setSurface(null) }.get(250, TimeUnit.MILLISECONDS)
        } catch (e: Exception) {
            // slow or dead core; the deathRecipient handles the rest
        }
    }

    // ---- Input ----

    /** Touch with the on-screen controller hidden: shows it again. */
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN && touchControls.visibility != View.VISIBLE) {
            touchControls.visibility = View.VISIBLE
            return true
        }
        return super.onTouchEvent(event)
    }

    /** The event comes from a controller (not from the keyboard or the screen). */
    private fun isPad(event: android.view.InputEvent): Boolean {
        if (event.isFromSource(InputDevice.SOURCE_GAMEPAD) || event.isFromSource(InputDevice.SOURCE_JOYSTICK)) return true
        // Some controllers' d-pad arrives as SOURCE_DPAD: what counts is what the device is.
        val sources = event.device?.sources ?: return false
        return sources and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD ||
            sources and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK
    }

    /**
     * Which player the event belongs to: each controller gets its own in the
     * order it presses something; the keyboard is player 1. null: there are already 4 controllers.
     */
    private fun portFor(event: android.view.InputEvent, assign: Boolean = true): Int? {
        if (!isPad(event)) return 0
        val id = event.deviceId
        if (!assign) return ports.assigned(id)
        val before = ports.assigned(id)
        val port = ports.portOf(id)
        if (before == null && port != null) syncPlayers()
        return port
    }

    /** Physical controller in use: the on-screen one gets out of the way. */
    private fun physicalInput(event: android.view.InputEvent) {
        val fromPad = isPad(event)
        if (fromPad && appSettings.autoHideTouch && touchControls.visibility == View.VISIBLE) {
            touchControls.release()
            touchControls.visibility = View.GONE
        }
    }

    private fun hasGamepad(): Boolean = InputDevice.getDeviceIds().any { id ->
        val sources = InputDevice.getDevice(id)?.sources ?: 0
        sources and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD ||
            sources and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK
    }

    /**
     * With the menu open, the controller navigates it: A confirms (becomes the
     * DPAD_CENTER that Compose understands) and B goes back to the game. Outside the menu,
     * the MODE button (the one in the middle of the controller) opens the menu.
     */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_UP) {
            // Released a hotkey's key: undoes the hold ones, and the key goes neither to the game nor to the menu.
            heldHotkeys.remove(event.deviceId to event.keyCode)?.let {
                hotkeyUp(it)
                return true
            }
        }
        if (event.keyCode == KeyEvent.KEYCODE_BUTTON_MODE) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                if (menuOpen) closeMenu() else openMenu()
            }
            return true
        }
        val capturing = pad.capturing
        if (menuOpen && capturing != null && !PadMapping.reserved(event.keyCode)) {
            // Remapping: the key goes to the chosen button, not to the menu.
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                padMapping.assign(padScope, capturing, event.keyCode)
                keyMap = padMapping.map()
                pad = padState()
            }
            return true
        }
        if (menuOpen) {
            when (event.keyCode) {
                KeyEvent.KEYCODE_BUTTON_A, KeyEvent.KEYCODE_BUTTON_START ->
                    return super.dispatchKeyEvent(KeyEvent(event.action, KeyEvent.KEYCODE_DPAD_CENTER))
                KeyEvent.KEYCODE_BUTTON_B -> {
                    if (event.action == KeyEvent.ACTION_UP) menuBack()
                    return true
                }
            }
            // D-pad and the rest: Compose navigation, never the game.
            return super.dispatchKeyEvent(event)
        }
        return super.dispatchKeyEvent(event)
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if (menuOpen) return super.onKeyDown(keyCode, event)
        val bit = keyMap[keyCode] ?: return super.onKeyDown(keyCode, event)
        physicalInput(event)
        val port = portFor(event) ?: return true
        if (event.repeatCount != 0) return true
        if (bit == PadMapping.FAST_FORWARD) {
            fastKeyDown(event.eventTime)
            return true
        }
        val p = ports.pad(port)
        val hotkey = Hotkey.of(bit)
        if (hotkeysOn && hotkey != null && p.buttons and Hotkey.BUTTON != 0) {
            // Select + button: the hotkey, and the game stops seeing Select.
            heldHotkeys[event.deviceId to keyCode] = hotkey
            p.buttons = p.buttons and Hotkey.BUTTON.inv()
            sendInput(port)
            hotkeyDown(hotkey)
            return true
        }
        p.buttons = p.buttons or bit
        sendInput(port)
        return true
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent): Boolean {
        val bit = keyMap[keyCode] ?: return super.onKeyUp(keyCode, event)
        if (bit == PadMapping.FAST_FORWARD) {
            fastKeyUp(event.eventTime)
            return true
        }
        val port = portFor(event, assign = false) ?: return true
        val p = ports.pad(port)
        p.buttons = p.buttons and bit.inv()
        sendInput(port)
        return true
    }

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (menuOpen) return super.onGenericMotionEvent(event)
        if (event.isFromSource(InputDevice.SOURCE_JOYSTICK) && event.actionMasked == MotionEvent.ACTION_MOVE) {
            physicalInput(event)
            val port = portFor(event) ?: return true
            val p = ports.pad(port)
            p.lx = event.getAxisValue(MotionEvent.AXIS_X)
            p.ly = event.getAxisValue(MotionEvent.AXIS_Y)
            p.axisDpad = PadAxes.dpad(
                event.getAxisValue(MotionEvent.AXIS_HAT_X),
                event.getAxisValue(MotionEvent.AXIS_HAT_Y),
                p.lx,
                p.ly,
            )
            p.rx = event.getAxisValue(MotionEvent.AXIS_Z)
            p.ry = event.getAxisValue(MotionEvent.AXIS_RZ)
            // Each manufacturer uses a different axis for the triggers; take the largest.
            p.l2 = maxOf(event.getAxisValue(MotionEvent.AXIS_LTRIGGER), event.getAxisValue(MotionEvent.AXIS_BRAKE))
            p.r2 = maxOf(event.getAxisValue(MotionEvent.AXIS_RTRIGGER), event.getAxisValue(MotionEvent.AXIS_GAS))
            sendInput(port)
            return true
        }
        return super.onGenericMotionEvent(event)
    }

    /**
     * Writes player [port] into shared memory; the core sees it on the next frame.
     * No binder. Player 1 adds the on-screen controller and the gyro.
     */
    private fun sendInput(port: Int = 0) {
        val p = ports.pad(port)
        // Wii (but the Classic Controller): the right stick moves the remote's
        // pointer ([WiiAim]) instead of reaching the core.
        val aim = stickAims
        val (sx, sy) = rightStick(port)
        if (aim && WiiAim.moving(sx, sy)) startAimTicks()
        val bits = if (isWii) WiiAim.buttons(p.buttons or p.axisDpad, wiiRemote) else p.buttons or p.axisDpad
        if (port != 0) {
            if (aim) {
                input?.write(port, bits, p.lx, p.ly, 0f, 0f, p.l2, p.r2, aims[port][0], aims[port][1], 0)
            } else {
                input?.write(port, bits, p.lx, p.ly, p.rx, p.ry, p.l2, p.r2)
            }
            return
        }
        val t = touch
        val left = t.lx != 0f || t.ly != 0f
        if (t.pointerDown) {
            aims[0][0] = t.px
            aims[0][1] = t.py
        }
        // Wii, as Starling's virtual mouse: a tap on the trackpad is the remote's A
        // at the pointer, a long still press its B.
        val click = if (!isWii) 0 else (if (t.tap) ICore.BUTTON_A else 0) or (if (t.longTap) ICore.BUTTON_B else 0)
        input?.write(
            0,
            bits or t.bits or click,
            ((if (left) t.lx else p.lx) + tiltX).coerceIn(-1f, 1f),
            if (left) t.ly else p.ly,
            if (aim) 0f else (sx + gyroX).coerceIn(-1f, 1f),
            if (aim) 0f else (sy + gyroY).coerceIn(-1f, 1f),
            p.l2,
            p.r2,
            if (isWii) aims[0][0] else t.px,
            if (isWii) aims[0][1] else t.py,
            if (t.pointerDown) InputChannel.POINTER_DOWN else 0,
        )
    }

    /** The right stick of player [port]: for player 1 the on-screen one while in use. */
    private fun rightStick(port: Int): Pair<Float, Float> {
        val p = ports.pad(port)
        if (port == 0 && (touch.rx != 0f || touch.ry != 0f)) return touch.rx to touch.ry
        return p.rx to p.ry
    }

    // ---- Wii pointer on the right stick, like a mouse ----
    private val stickAims: Boolean get() = isWii && wiiRemote != WiiRemote.CLASSIC
    /** Each player's pointer, 0 to 1 across the screen. */
    private val aims = Array(InputChannel.PORTS) { floatArrayOf(0.5f, 0.5f) }
    private var aimTicking = false
    private var aimLast = 0L
    private val aimTick = object : Runnable {
        override fun run() {
            val now = SystemClock.uptimeMillis()
            val dt = (now - aimLast).coerceIn(1L, 50L) / 1000f
            aimLast = now
            var moving = false
            for (port in 0 until InputChannel.PORTS) {
                val (x, y) = rightStick(port)
                if (!WiiAim.moving(x, y)) continue
                moving = true
                val h = surfaceView.height
                WiiAim.step(aims[port], x, y, dt, if (h > 0) surfaceView.width.toFloat() / h else 16f / 9f)
                if (port == 0) touchControls.pointAt(aims[0][0], aims[0][1])
                sendInput(port)
            }
            aimTicking = moving && !menuOpen && !isFinishing
            if (aimTicking) fpsHandler.postDelayed(this, AIM_TICK_MS)
        }
    }

    /** The stick left the dead zone: the pointer moves every frame until it comes back. */
    private fun startAimTicks() {
        if (aimTicking || menuOpen) return
        aimTicking = true
        aimLast = SystemClock.uptimeMillis()
        fpsHandler.postDelayed(aimTick, AIM_TICK_MS)
    }

    private fun sendAll() {
        for (port in 0 until InputChannel.PORTS) sendInput(port)
    }

    /** The game's other files (tracks of a .cue, discs of a .m3u). */
    private fun extraFiles(): List<Uri> {
        val clip = intent.clipData ?: return emptyList()
        // Item 0 of the clip is the ROM itself (see [intent]).
        return (1 until clip.itemCount).mapNotNull { clip.getItemAt(it).uri }
    }

    /** File name (the core needs the extension; the fd doesn't say). */
    private fun displayName(uri: Uri): String? =
        runCatching {
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                if (it.moveToFirst()) it.getString(0) else null
            }
        }.getOrNull() ?: uri.lastPathSegment?.substringAfterLast('/')

    companion object {
        private const val TAG = "AnyConsole"
        /** Speed of the fast-forward hotkey (Select + R1). */
        private const val FAST_FORWARD_SPEED = 3f
        /** The last address typed to join (netplay prefs). */
        private const val NET_LAST = "last"
        /** The fast-forward key held this long works as hold, not as an on/off tap. */
        private const val FAST_KEY_HOLD_MS = 400L
        /** How long each achievement notice stays on screen. */
        private const val BANNER_MS = 4000L
        private const val PROGRESS_MS = 1500L
        /** FPS counter in landscape: below the on-screen controller's shoulders (see TouchLayout). */
        private const val FPS_BELOW_SHOULDERS_DP = 60
        /** rad/s: below this the gyro is a steady hand. */
        private const val GYRO_NOISE = 0.03f
        /** Gravity on the screen axis (m/s²) that means a fully pushed stick: ~25° of tilt. */
        private const val TILT_FULL = 4.15f
        /** Dolphin's pointer: "1" the right stick, "2" the pointer device (the finger, and the stick through [WiiAim]). */
        private const val DOLPHIN_IR_MODE = "dolphin_ir_mode"
        /** Dolphin flips the remote sideways on L3 by default; the menu picks it per game instead. */
        private const val DOLPHIN_SIDEWAYS_HOTKEY = "dolphin_hotkey_sideways_toggle"
        private const val AIM_TICK_MS = 16L
        /** Below this (about 2°) it's the hand, not steering. */
        private const val TILT_DEADZONE = 0.08f
        private const val EXTRA_PACKAGE = "com.anyconsole.extra.CORE_PACKAGE"
        private const val EXTRA_SERVICE = "com.anyconsole.extra.CORE_SERVICE"
        private const val EXTRA_RUNTIME = "com.anyconsole.extra.CORE_RUNTIME"
        private const val EXTRA_CONSOLE = "com.anyconsole.extra.CONSOLE"
        private const val EXTRA_RESUME = "com.anyconsole.extra.RESUME"

        /**
         * `extras`: the game's other files, handed to the core through
         * [ICore.addFile]. They go in the ClipData (item 0 is the ROM) so the
         * read permission passes along with [rom]'s.
         */
        fun intent(
            context: Context,
            core: CoreInfo,
            rom: Uri,
            extras: List<Uri> = emptyList(),
            console: String = core.console,
            /** Continue where you left off (the state saved on exit), if there is one. */
            resume: Boolean = false,
        ): Intent =
            Intent(context, GameActivity::class.java)
                .setData(rom)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                .putExtra(EXTRA_PACKAGE, core.packageName)
                .putExtra(EXTRA_SERVICE, core.serviceName)
                .putExtra(EXTRA_RUNTIME, core.runtimeId)
                .putExtra(EXTRA_CONSOLE, console)
                .putExtra(EXTRA_RESUME, resume)
                .apply {
                    if (extras.isNotEmpty()) {
                        val clip = ClipData.newRawUri("game", rom)
                        extras.forEach { clip.addItem(ClipData.Item(it)) }
                        clipData = clip
                    }
                }
    }
}
