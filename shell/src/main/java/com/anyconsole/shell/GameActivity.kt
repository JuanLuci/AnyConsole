package com.anyconsole.shell

import android.content.ClipData
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.res.Configuration
import android.net.Uri
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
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
import com.anyconsole.shell.game.OptionsState
import com.anyconsole.shell.game.Hotkey
import com.anyconsole.shell.game.PadMapping
import com.anyconsole.shell.game.PadPorts
import com.anyconsole.shell.game.PadState
import com.anyconsole.shell.game.SaveStates
import com.anyconsole.shell.game.SlotConfirm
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
import java.io.IOException
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Tela de jogo. Conecta no Service do core (outro processo), entrega a ROM,
 * a Surface e o canal de input.
 *
 * Toda chamada ao core passa por [coreThread]: chamadas binder são síncronas
 * e loadGame() pode demorar, então nada disso pode rodar na main thread.
 * Uma thread só também garante a ordem das chamadas.
 *
 * O input não usa binder: cada evento é escrito direto na shared memory
 * ([input]), na main thread, e o core lê uma vez por frame.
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

    // ---- Menu do jogo (estado lido pelo Compose) ----
    private var menuOpen by mutableStateOf(false)
    private var slots by mutableStateOf(emptyList<SaveStates.Slot>())
    private var touchShown by mutableStateOf(true)
    private var menuPage by mutableStateOf(MenuPage.MAIN)
    private var options by mutableStateOf(OptionsState())
    private var pad by mutableStateOf(PadState())
    /** Salvar por cima ou carregar, esperando confirmação. */
    private var confirm by mutableStateOf<SlotConfirm?>(null)

    /** Vibração do jogo (API 7). Lê [core] de outra thread: por isso o @Volatile dele. */
    private val rumble by lazy { Rumble(this) { core.takeIf { apiVersion >= 7 && appSettings.rumble && !menuOpen } } }
    /** Velocidade do jogo (1 normal); volta ao normal a cada jogo. */
    private var speed = 1f
    /** Discos do jogo (API 7), lidos ao abrir o menu. */
    private var discs by mutableStateOf<Discs?>(null)
    private var cheats by mutableStateOf(CheatsState())
    private var extras by mutableStateOf(ExtrasState())
    /** Arquivo pra guardar o controle da tela ([TouchSettings.export]). */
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
    /** O core aceitou trapaças da última vez (some quando recusa). */
    @Volatile private var cheatsSupported = true
    /** Arquivo .cht escolhido no seletor do sistema. */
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

    // ---- RetroAchievements (API 7, com a conta entrada) ----
    private val cheevosAccount by lazy { Cheevos.Account(this) }
    @Volatile private var cheevos: CheevosSession? = null
    /** Modo hardcore valendo neste jogo (fixo do começo ao fim). */
    @Volatile private var hardcore = false
    /** O jogo tem conquistas (o core identificou): mostra o botão no menu. */
    private var cheevosOn by mutableStateOf(false)
    /** A lista da página de conquistas; null carregando. */
    private var achievements by mutableStateOf<Cheevos.Achievements?>(null)
    private lateinit var banner: TextView
    private val bannerQueue = ArrayDeque<String>()
    private var bannerShowing = false

    // ---- Contador de FPS (API 7): lê os contadores do core a cada segundo ----
    private lateinit var fpsView: TextView
    private val fpsMeter = FpsMeter()
    private val fpsHandler = Handler(Looper.getMainLooper())
    private var showFps = false
    /** Uma leitura por vez na fila do [coreThread]. */
    private var fpsPending = false
    private val fpsTick = object : Runnable {
        override fun run() {
            pollFps()
            fpsHandler.postDelayed(this, 1000)
        }
    }
    /** Versão do contrato do core: 4 tem reset, 5 lista as opções. */
    @Volatile private var apiVersion = 0
    /** O core: o baixado, ou pacote/serviço do plugin. */
    private val coreKey by lazy {
        SaveStates.coreKey(intent.getStringExtra(EXTRA_RUNTIME), intent.getStringExtra(EXTRA_PACKAGE), intent.getStringExtra(EXTRA_SERVICE))
    }
    /** A última tela do jogo, copiada ao abrir o menu: miniatura dos slots e captura de tela. */
    @Volatile private var lastFrame: Bitmap? = null
    /** O último salvar ou carregar, pra desfazer. */
    private var undo by mutableStateOf<SaveStates.Undo?>(null)
    /** Saindo: o estado automático está sendo salvo. */
    private var leaving = false
    private val states by lazy { SaveStates(java.io.File(filesDir, "states"), intent.data.toString(), coreKey) }
    private val coreOptions by lazy { CoreOptionStore(this, coreKey) }
    /** O jogo (mesmo id da biblioteca: o endereço da ROM). */
    private val gameId by lazy { intent.data.toString() }
    /** Opções do core só deste jogo, por cima de [coreOptions]. */
    private val gameCoreOptions by lazy { CoreOptionStore(this, coreKey, gameId) }
    private val appSettings by lazy { AppSettings(this) }
    private val touchSettings by lazy { TouchSettings(this) }
    private val padMapping by lazy {
        PadMapping(this, intent.getStringExtra(EXTRA_CONSOLE)?.takeIf { it.isNotEmpty() }, gameId)
    }
    /** Onde a página do controle está editando. */
    private var padScope = PadMapping.Scope.ALL
    /** keyCode -> bit do controle físico ([PadMapping]). */
    private var keyMap: Map<Int, Int> = PadMapping.DEFAULT

    /** Escrito só na main thread. */
    private var input: InputChannel? = null
    /** Cada controle físico num jogador, com o que ele aperta. */
    private val ports = PadPorts()
    /** Controle na tela: do jogador 1, botões somados aos dele, analógicos no lugar dos físicos enquanto em uso. */
    private var touch = TouchTracker.Output()
    /** Atalhos com Select ([AppSettings.hotkeys]). */
    private var hotkeysOn = true
    /** Atalhos apertados (controle, tecla): soltar a tecla desfaz os de segurar. */
    private val heldHotkeys = HashMap<Pair<Int, Int>, Hotkey>()

    /** Controle desconectado: a vaga dele fica livre. */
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

    // ---- Mira pelo giroscópio: soma no analógico direito ----
    private var aimPrefs = AimPrefs()
    private val sensors by lazy { getSystemService(SENSOR_SERVICE) as SensorManager }
    private var gyroListening = false
    private var gyroX = 0f
    private var gyroY = 0f
    private val gyroListener = object : SensorEventListener {
        override fun onSensorChanged(e: SensorEvent) {
            val (sx, sy) = screenAxes(e.values[0], e.values[1])
            // rad/s em volta dos eixos da tela. Virar o aparelho pra esquerda (em
            // volta do eixo vertical) olha pra esquerda; inclinar o topo pra trás
            // olha pra cima. Abaixo de GYRO_NOISE é a mão parada.
            fun rate(v: Float) = if (kotlin.math.abs(v) < GYRO_NOISE) 0f else v * aimPrefs.gyroSensitivity
            val (x, y) = AimCurve.shape(-rate(sy), -rate(sx), aimPrefs.antiDeadzone)
            gyroX = x
            gyroY = if (aimPrefs.invertY) -y else y
            sendInput()
        }

        override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
    }

    // ---- Inclinar pra virar: a gravidade no eixo X da tela vira o analógico esquerdo ----
    private var tiltListening = false
    private var tiltX = 0f
    private val tiltListener = object : SensorEventListener {
        override fun onSensorChanged(e: SensorEvent) {
            // m/s² no eixo X da tela: virar como volante pra direita abaixa a
            // borda direita, e o eixo X (que aponta pra ela) mede gravidade negativa.
            val (sx, _) = screenAxes(e.values[0], e.values[1])
            val v = -sx / TILT_FULL
            tiltX = if (kotlin.math.abs(v) < TILT_DEADZONE) 0f else v.coerceIn(-1f, 1f)
            sendInput()
        }

        override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
    }

    private val deathRecipient = IBinder.DeathRecipient { runOnUiThread { fail(getString(R.string.core_crashed)) } }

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
                // Volta pras opções, com o jogo ainda pausado.
                menuView.visibility = View.VISIBLE
            }
            // Com controle físico conectado, o da tela começa escondido; volta no primeiro toque.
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
                        )
                    }
                }
            }
        }
        fpsView = fpsOverlay()
        showFps = appSettings.showFps
        updateFpsView()
        banner = bannerOverlay()
        setContentView(
            FrameLayout(this).apply {
                addView(surfaceView)
                addView(fpsView)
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
        // Foi pro fundo: o sistema pode matar o app lá, então já fica salvo onde parou.
        val c = core
        if (c != null && !isFinishing && !leaving && !isChangingConfigurations) coreThread.execute { saveAuto(c) }
    }

    override fun onPause() {
        touchControls.release()
        // Volta pro jogo pausado, com o menu aberto.
        if (core != null && !isFinishing) openMenu()
        updateLive()
        super.onPause()
    }

    // ---- Menu do jogo ----

    /** Pausa (o core sem Surface para de emular e cala o áudio) e mostra o menu. */
    private fun openMenu() {
        if (menuOpen || core == null) return
        touchControls.release()
        stopHotkeyHolds()
        ports.releaseAll()
        sendAll()
        menuOpen = true
        menuPage = MenuPage.MAIN
        confirm = null
        // O jogo pausa: o tempo parado não entra na próxima leitura.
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

    /** Voltar no menu: da página de opções pra principal; da principal pro jogo. */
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

    /** Voltar no tempo enquanto o botão (da tela ou o atalho do controle) está apertado. */
    private var rewinding = false

    private fun setRewinding(on: Boolean) {
        if (on == rewinding || apiVersion < 7 || !appSettings.rewind || hardcore) return
        rewinding = on
        val value = on.toString()
        onCore { it.setOption(ICore.OPTION_REWINDING, value) }
    }

    /** Copia a tela do jogo (antes do menu tirar a Surface do core); depois chama [then], copiando ou não. */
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

    /** Botões de acelerar e voltar no tempo da tela: apertou ou soltou. */
    private fun touchActions(was: Int, now: Int) {
        val changed = was xor now
        if (changed and TouchLayout.ACTION_FAST != 0) setFastForward(now and TouchLayout.ACTION_FAST != 0)
        if (changed and TouchLayout.ACTION_REWIND != 0) setRewinding(now and TouchLayout.ACTION_REWIND != 0)
    }

    /** Os botões de ação que a tela mostra: precisam da API 7 (e voltar no tempo, da opção ligada). */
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

    // ---- Atalhos do controle (Select + botão) ----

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

    /** Solta acelerar e voltar no tempo (menu abrindo); a tecla solta depois não faz nada. */
    private fun stopHotkeyHolds() {
        setFastForward(false)
        setRewinding(false)
    }

    private var fastForward = false

    /** Acelerar enquanto o atalho está apertado; soltar volta pra velocidade escolhida no menu. */
    private fun setFastForward(on: Boolean) {
        if (on == fastForward || apiVersion < 7) return
        fastForward = on
        val value = (if (on) maxOf(FAST_FORWARD_SPEED, speed) else speed).toString()
        onCore { it.setOption(ICore.OPTION_SPEED, value) }
    }

    /** Salva o estado automático (continuar de onde parou). Na thread do core. */
    private fun saveAuto(c: ICore) {
        if (!appSettings.autoSave) return
        try {
            if (states.saveAuto(c, apiVersion)) lastFrame?.let { runCatching { states.saveThumb(null, it) } }
        } catch (e: IOException) {
            Log.w(TAG, "Não salvou o estado automático", e)
        }
    }

    /** Captura de tela em Imagens/AnyConsole. */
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

    /** Guarda as trapaças do jogo e manda as ligadas pro core. */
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

    /** Pede ao core a lista de opções (API 5) e mostra. */
    private fun refreshCoreOptions() {
        if (apiVersion < 5) {
            options = options.copy(core = emptyList(), coreTooOld = true)
            return
        }
        onCore { c ->
            val list = CoreOption.parse(c.options)
            runOnUiThread { options = options.copy(core = list, coreTooOld = false) }
        }
    }

    /** Muda imagem pra todos os jogos ou só pra este ([OptionsState.perGame]) e aplica na hora. */
    private fun setView(view: GameView) {
        if (options.perGame) {
            val o = appSettings.overrides(gameId)
            appSettings.setOverrides(gameId, GameOverrides(view.scale, view.sharp, o.sound, view.aspect, view.zoom, view.align, view.effect))
        } else {
            // O som fica de fora: vale a partir do próximo jogo.
            appSettings.view = view.copy(sound = appSettings.view.sound)
        }
        options = options.copy(view = view)
        onCore { applyView(it, view) }
    }

    /** Só a imagem: o som vale a partir do próximo jogo. */
    private fun applyView(c: ICore, view: GameView) {
        if (apiVersion < 2) return
        for ((key, value) in view.options()) if (key != ICore.OPTION_AUDIO) c.setOption(key, value)
    }

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()

    // ---- Conquistas ----

    /** Começa a buscar os pedidos e avisos das conquistas no core. */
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
            // Progresso muda muito: só aparece com a faixa livre, sem fila.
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

    /** Faixa dos avisos das conquistas: em cima, no meio; não pega toque. */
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

    /** Bloqueado no modo hardcore: avisa e devolve true. */
    private fun blockedByHardcore(): Boolean {
        if (hardcore) toast(getString(R.string.cheevos_hardcore_blocked))
        return hardcore
    }

    /** Texto pequeno no canto de cima, fora do recorte da câmera; não pega toque. */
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
                // Em paisagem L e R do controle da tela ficam nos cantos de cima: o texto vai pra baixo deles.
                val landscape = v.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
                val top = if (landscape) (FPS_BELOW_SHOULDERS_DP * density).toInt() else margin
                (v.layoutParams as FrameLayout.LayoutParams).setMargins(cut.left + margin, cut.top + top, margin, margin)
                v.requestLayout()
                insets
            }
        }
    }

    /** O que a página do controle físico mostra. */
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

    /** Os controles mudaram de jogador: a vibração segue. */
    private fun syncPlayers() {
        rumble.pads = IntArray(InputChannel.PORTS) { ports.deviceAt(it) ?: -1 }
        if (menuOpen && menuPage == MenuPage.PAD) pad = padState(pad.capturing)
    }

    /** Giroscópio e vibração: só com o jogo rodando. */
    private fun updateLive() {
        updateGyro()
        if (!menuOpen && !isFinishing && core != null && appSettings.rumble) rumble.start() else rumble.stop()
    }

    /** Giroscópio e inclinação só escutam com a opção ligada e o jogo rodando. */
    private fun updateGyro() {
        updateTilt()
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

    /** Eixos X e Y do aparelho nos eixos da tela (X pra direita, Y pra cima), pela rotação. */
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

    /** Lê os contadores do core (só API 7, com o jogo rodando) e atualiza o texto. */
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

    /** "38,5 °C · 85% · quente": bateria e, se esquentando, o aviso do sistema. */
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
            // Hardcore: sem câmera lenta.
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

        override fun toggleRewind() {
            if (blockedByHardcore()) return
            appSettings.rewind = !appSettings.rewind
            options = options.copy(rewind = appSettings.rewind)
            updateTouchActions()
            val on = appSettings.rewind.toString()
            onCore { it.setOption(ICore.OPTION_REWIND, on) }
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
                e.message ?: getString(R.string.menu_state_failed)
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
            // Desfazer é carregar um estado.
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
            // Salva onde parou antes de sair (o core morre junto com a tela).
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
                rumble = appSettings.rumble,
                rewind = appSettings.rewind,
                runahead = appSettings.runahead,
                pointer = touchSettings.pointer(touchControls.console),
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
            // Mostra já; a lista volta do core com o valor que ele aceitou.
            options = options.copy(core = options.core?.map { if (it.key == key) it.copy(value = value) else it })
            onCore { it.setOption(key, value) }
            refreshCoreOptions()
        }

        override fun resetCoreOptions() {
            (if (options.perGame) gameCoreOptions else coreOptions).clear()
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
            // Volta pras opções gerais: apaga o que o jogo mudou e reaplica o geral.
            val gameKeys = gameCoreOptions.saved().keys
            appSettings.clearOverrides(gameId)
            gameCoreOptions.clear()
            val view = appSettings.view
            options = options.copy(perGame = false, view = view)
            val global = coreOptions.saved()
            onCore { c ->
                applyView(c, view)
                for (key in gameKeys) global[key]?.let { c.setOption(key, it) }
            }
            refreshCoreOptions()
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
        fpsHandler.removeCallbacks(fpsTick)
        rumble.stop()
        getSystemService(InputManager::class.java)?.unregisterInputDeviceListener(deviceListener)
        sensors.unregisterListener(gyroListener)
        sensors.unregisterListener(tiltListener)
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

    // ---- Conexão com o core ----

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
                // Core baixado (versão GitHub): diz ao serviço do app qual carregar, antes de tudo.
                intent.getStringExtra(EXTRA_RUNTIME)?.let { c.setOption(ICore.OPTION_RUNTIME_CORE, it) }
                if (version >= 2) {
                    displayName(rom)?.let { c.setOption(ICore.OPTION_ROM_NAME, it) }
                    // Imagem e som deste jogo (core antigo ignora).
                    for ((key, value) in appSettings.viewFor(gameId).options()) c.setOption(key, value)
                    if (version >= 7) {
                        c.setOption(ICore.OPTION_REWIND, appSettings.rewind.toString())
                        c.setOption(ICore.OPTION_RUNAHEAD, appSettings.runahead.toString())
                        // Conquistas: a conta vai antes do load (o core identifica o jogo nele).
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
                    // O que o usuário escolheu nas opções deste core (ganha dos padrões do
                    // plugin), e por cima o que mudou só pra este jogo.
                    for ((key, value) in coreOptions.saved() + gameCoreOptions.saved()) c.setOption(key, value)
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
                // O binder duplica o descritor pro processo do core; o nosso fecha aqui.
                pfd.use { c.loadGame(it) }
                inputFd?.use { c.setInputChannel(it) }
                // Continuar de onde parou: o estado salvo ao sair, se houver.
                if (intent.getBooleanExtra(EXTRA_RESUME, false) && appSettings.autoSave && states.hasAuto()) {
                    if (hardcore) {
                        // Hardcore não carrega estado: o jogo começa do início.
                        runOnUiThread { toast(getString(R.string.cheevos_resume_hardcore)) }
                    } else {
                        val resumed = runCatching { states.loadAuto(c, version) }.getOrDefault(false)
                        runOnUiThread { toast(getString(if (resumed) R.string.game_resumed else R.string.game_resume_failed)) }
                    }
                }
                if (version >= 7 && !hardcore) {
                    // Trapaças ligadas deste jogo, depois do load (antes o core não tem a memória).
                    val codes = Cheats.codes(cheatStore.load())
                    if (codes.isNotEmpty()) cheatsSupported = c.setCheats(codes.toTypedArray())
                }
                if (currentSurface != null) c.setSurface(currentSurface)
                // O core só diz se vibra depois do load.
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
                // O core recusou o jogo (falta BIOS, sem espaço, formato...):
                // a exceção atravessa o binder com o motivo.
                Log.w(TAG, "Core não abriu $rom", e)
                runOnUiThread { failWithDialog(e.message ?: getString(R.string.error_rom)) }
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

    /** Como [fail], mas numa janela: o motivo pode ser longo (onde pôr a BIOS). */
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
        // Com o menu aberto o jogo fica pausado: a Surface volta ao fechar.
        if (!menuOpen) onCore { it.setSurface(holder.surface) }
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        surface = null
        val c = core ?: return
        // A Surface deixa de valer quando este método retorna: espera o core
        // soltar, com limite pra não travar a UI se ele não responder.
        try {
            coreThread.submit { c.setSurface(null) }.get(250, TimeUnit.MILLISECONDS)
        } catch (e: Exception) {
            // core lento ou morto; o deathRecipient cuida do resto
        }
    }

    // ---- Input ----

    /** Toque com o controle da tela escondido: mostra ele de volta. */
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN && touchControls.visibility != View.VISIBLE) {
            touchControls.visibility = View.VISIBLE
            return true
        }
        return super.onTouchEvent(event)
    }

    /** O evento vem de um controle (não do teclado nem da tela). */
    private fun isPad(event: android.view.InputEvent): Boolean {
        if (event.isFromSource(InputDevice.SOURCE_GAMEPAD) || event.isFromSource(InputDevice.SOURCE_JOYSTICK)) return true
        // O direcional de alguns controles chega como SOURCE_DPAD: vale o que o aparelho é.
        val sources = event.device?.sources ?: return false
        return sources and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD ||
            sources and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK
    }

    /**
     * De qual jogador é o evento: cada controle fica com o seu na ordem em
     * que aperta algo; teclado é o jogador 1. null: já tem 4 controles.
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

    /** Controle físico em uso: o da tela sai da frente. */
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
     * Com o menu aberto, o controle navega nele: A confirma (vira o
     * DPAD_CENTER que o Compose entende) e B volta pro jogo. Fora do menu,
     * o botão MODE (o do meio do controle) abre o menu.
     */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_UP) {
            // Soltou a tecla de um atalho: desfaz os de segurar, e a tecla não vai pro jogo nem pro menu.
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
            // Remapeando: a tecla vai pro botão escolhido, não pro menu.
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
            // Direcional e o resto: navegação do Compose, nunca o jogo.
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
        val p = ports.pad(port)
        val hotkey = Hotkey.of(bit)
        if (hotkeysOn && hotkey != null && p.buttons and Hotkey.BUTTON != 0) {
            // Select + botão: o atalho, e o jogo para de ver o Select.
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
            // Cada fabricante usa um eixo pros gatilhos; fica com o maior.
            p.l2 = maxOf(event.getAxisValue(MotionEvent.AXIS_LTRIGGER), event.getAxisValue(MotionEvent.AXIS_BRAKE))
            p.r2 = maxOf(event.getAxisValue(MotionEvent.AXIS_RTRIGGER), event.getAxisValue(MotionEvent.AXIS_GAS))
            sendInput(port)
            return true
        }
        return super.onGenericMotionEvent(event)
    }

    /**
     * Escreve o jogador [port] na shared memory; o core vê no próximo frame.
     * Sem binder. O jogador 1 soma o controle da tela e o giroscópio.
     */
    private fun sendInput(port: Int = 0) {
        val p = ports.pad(port)
        if (port != 0) {
            input?.write(port, p.buttons or p.axisDpad, p.lx, p.ly, p.rx, p.ry, p.l2, p.r2)
            return
        }
        val t = touch
        val left = t.lx != 0f || t.ly != 0f
        val right = t.rx != 0f || t.ry != 0f
        input?.write(
            0,
            p.buttons or p.axisDpad or t.bits,
            ((if (left) t.lx else p.lx) + tiltX).coerceIn(-1f, 1f),
            if (left) t.ly else p.ly,
            ((if (right) t.rx else p.rx) + gyroX).coerceIn(-1f, 1f),
            ((if (right) t.ry else p.ry) + gyroY).coerceIn(-1f, 1f),
            p.l2,
            p.r2,
            t.px,
            t.py,
            if (t.pointerDown) InputChannel.POINTER_DOWN else 0,
        )
    }

    private fun sendAll() {
        for (port in 0 until InputChannel.PORTS) sendInput(port)
    }

    /** Os outros arquivos do jogo (trilhas de um .cue, discos de um .m3u). */
    private fun extraFiles(): List<Uri> {
        val clip = intent.clipData ?: return emptyList()
        // O item 0 do clip é a própria ROM (ver [intent]).
        return (1 until clip.itemCount).mapNotNull { clip.getItemAt(it).uri }
    }

    /** Nome do arquivo (o core precisa da extensão; o fd não diz). */
    private fun displayName(uri: Uri): String? =
        runCatching {
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                if (it.moveToFirst()) it.getString(0) else null
            }
        }.getOrNull() ?: uri.lastPathSegment?.substringAfterLast('/')

    companion object {
        private const val TAG = "AnyConsole"
        /** Velocidade do atalho de acelerar (Select + R1). */
        private const val FAST_FORWARD_SPEED = 3f
        /** Quanto cada aviso das conquistas fica na tela. */
        private const val BANNER_MS = 4000L
        private const val PROGRESS_MS = 1500L
        /** Contador de FPS em paisagem: abaixo dos ombros do controle da tela (ver TouchLayout). */
        private const val FPS_BELOW_SHOULDERS_DP = 60
        /** rad/s: abaixo disso o giroscópio é a mão parada. */
        private const val GYRO_NOISE = 0.03f
        /** Gravidade no eixo da tela (m/s²) que é o analógico no fim: ~25° de inclinação. */
        private const val TILT_FULL = 4.15f
        /** Abaixo disso (uns 2°) é a mão, não virada. */
        private const val TILT_DEADZONE = 0.08f
        private const val EXTRA_PACKAGE = "com.anyconsole.extra.CORE_PACKAGE"
        private const val EXTRA_SERVICE = "com.anyconsole.extra.CORE_SERVICE"
        private const val EXTRA_RUNTIME = "com.anyconsole.extra.CORE_RUNTIME"
        private const val EXTRA_CONSOLE = "com.anyconsole.extra.CONSOLE"
        private const val EXTRA_RESUME = "com.anyconsole.extra.RESUME"

        /**
         * `extras`: os outros arquivos do jogo, entregues ao core por
         * [ICore.addFile]. Vão no ClipData (item 0 é a ROM) pra que a
         * permissão de leitura passe junto com a de [rom].
         */
        fun intent(
            context: Context,
            core: CoreInfo,
            rom: Uri,
            extras: List<Uri> = emptyList(),
            console: String = core.console,
            /** Continuar de onde parou (o estado salvo ao sair), se houver. */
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
