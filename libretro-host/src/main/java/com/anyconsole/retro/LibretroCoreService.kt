// SPDX-License-Identifier: MPL-2.0
package com.anyconsole.retro

import android.app.Service
import android.content.ComponentName
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.IBinder
import android.os.ParcelFileDescriptor
import android.os.Process
import android.system.Os
import android.view.Surface
import com.anyconsole.core.CallerCheck
import com.anyconsole.core.ICore
import java.io.File

/**
 * Base for a plugin that runs a libretro core. The plugin only has to say which
 * .so to load and declare the service in the manifest (see cores/mgba in the cores repository):
 *
 * ```
 * class MgbaCoreService : LibretroCoreService() {
 *     override val coreLibrary = "libmgba_libretro.so"
 * }
 * ```
 *
 * The rest comes from the service's `<meta-data>`: options with our own value
 * ([ICore.META_OPTIONS]) and environment variables ([ICore.META_ENV]). The same
 * manifest becomes the `core.json` of the package downloaded by the GitHub build
 * (package-cores.ps1 in the cores repository), so both paths run the core the same way.
 *
 * Video, audio, input and saves live in the native adapter (runtime/retro). Each
 * plugin runs in its own process, which is killed at the end of the session:
 * libretro cores cannot be trusted to restart inside the same process.
 */
abstract class LibretroCoreService : Service() {

    /** The core: name of the .so inside the APK (e.g. "libmgba_libretro.so") or an absolute path. */
    protected abstract val coreLibrary: String

    /** BIOS and system files the user provides. */
    protected open val systemDir: File get() = File(filesDir, "system")

    /** Battery saves (.srm). */
    protected open val saveDir: File get() = File(filesDir, "saves")

    /**
     * libretro options with our own value, applied before the load when the
     * shell did not send another value for the same key. E.g. Nestopia turns on
     * the NTSC filter by default, which blurs the image and is heavy on the phone. By
     * default they come from the service's [ICore.META_OPTIONS].
     */
    protected open val defaultOptions: Map<String, String> get() = parsePairs(serviceMeta?.getString(ICore.META_OPTIONS))

    /** Environment variables before the load; by default from the service's [ICore.META_ENV]. */
    protected open val environment: Map<String, String> get() = parsePairs(serviceMeta?.getString(ICore.META_ENV))

    /**
     * System files that ship in the APK (not BIOS: fonts, shaders,
     * the emulator's own tables), in `assets/system/`. Copied to
     * [systemDir] before the first game and again when the APK changes. E.g.
     * Dolphin reads `dolphin-emu/Sys` and PPSSPP reads `PPSSPP/` from the system folder.
     */
    protected open val hasSystemAssets: Boolean get() = false

    /**
     * An `anyconsole.*` key the adapter does not know. Returns true if handled
     * (then it does not go to the core). E.g. the shell's service picks the core through here.
     */
    protected open fun onShellOption(key: String, value: String): Boolean = false

    /** Prepares the system folder before the load. */
    protected open fun prepareSystem() {
        if (hasSystemAssets) copySystemAssets()
    }

    /** Keys the shell already set in this session (they win over the defaults). */
    private val shellOptions = java.util.Collections.synchronizedSet(HashSet<String>())

    /**
     * Debuggable builds only: path to another core .so (in this app's
     * files) to load instead of [coreLibrary]. Used to test a new core
     * without installing another APK. See tools/headless/README.md.
     */
    @Volatile private var debugCore: String? = null

    private val debuggable: Boolean
        get() = applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0

    /** This service's `<meta-data>` in the manifest. */
    private val serviceMeta: Bundle? by lazy {
        val component = ComponentName(this, javaClass)
        runCatching {
            if (Build.VERSION.SDK_INT >= 33) {
                packageManager.getServiceInfo(component, PackageManager.ComponentInfoFlags.of(PackageManager.GET_META_DATA.toLong()))
            } else {
                @Suppress("DEPRECATION")
                packageManager.getServiceInfo(component, PackageManager.GET_META_DATA)
            }
        }.getOrNull()?.metaData
    }

    /** Only the AnyConsole shell may call (the Service is exported). */
    private val caller by lazy { CallerCheck(this) }

    private val binder = object : ICore.Stub() {
        override fun getApiVersion(): Int {
            caller.enforce()
            return ICore.API_VERSION
        }

        override fun loadGame(rom: ParcelFileDescriptor?) {
            caller.enforce()
            requireNotNull(rom) { "ROM ausente" }
            val lib = debugCore ?: coreLibrary
            prepareSystem()
            systemDir.mkdirs()
            saveDir.mkdirs()
            for ((name, value) in environment) {
                Os.setenv(name, value.replace("\$saves", saveDir.path).replace("\$system", systemDir.path), true)
            }
            for ((key, value) in defaultOptions) {
                if (key !in shellOptions) RetroNative.setOption(key, value)
            }
            val ok = rom.use {
                RetroNative.load(lib, systemDir.path, saveDir.path, File(cacheDir, "rom").path, it.fd)
            }
            check(ok) { RetroNative.lastError() ?: "o core não conseguiu abrir o jogo" }
        }

        override fun setSurface(surface: Surface?) {
            caller.enforce()
            replaceSurface(surface)
        }

        override fun setInputChannel(channel: ParcelFileDescriptor?) {
            caller.enforce()
            channel?.use { RetroNative.setInputChannel(it.fd) }
        }

        // Older shells pass the state whole through the binder; it goes by a
        // file in the cache, as saveStateTo / loadStateFrom do.
        override fun saveState(): ByteArray? {
            caller.enforce()
            return throughFile { f ->
                val ok = ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_WRITE_ONLY or ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE)
                    .use { RetroNative.saveStateTo(it.fd) }
                if (ok) f.readBytes() else null
            }
        }

        override fun loadState(state: ByteArray?) {
            caller.enforce()
            if (state == null) return
            throughFile { f ->
                f.writeBytes(state)
                ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY).use { RetroNative.loadStateFrom(it.fd) }
            }
        }

        override fun setOption(key: String?, value: String?) {
            caller.enforce()
            if (key == null || value == null) return
            if (key == OPTION_DEBUG_CORE) {
                debugCore = value.takeIf { debuggable && it.startsWith(filesDir.path + "/") && File(it).isFile }
                return
            }
            if (key.startsWith("anyconsole.") && onShellOption(key, value)) return
            shellOptions += key
            RetroNative.setOption(key, value)
        }

        override fun reset(): Boolean {
            caller.enforce()
            return RetroNative.reset()
        }

        override fun getOptions(): String {
            caller.enforce()
            return RetroNative.getOptions()
        }

        override fun getStats(): String {
            caller.enforce()
            return RetroNative.getStats()
        }

        override fun getRumble(port: Int): Int {
            caller.enforce()
            return RetroNative.getRumble(port)
        }

        override fun getDiscs(): String {
            caller.enforce()
            return RetroNative.getDiscs()
        }

        override fun setDisc(index: Int): Boolean {
            caller.enforce()
            return RetroNative.setDisc(index)
        }

        override fun setCheats(codes: Array<out String?>?): Boolean {
            caller.enforce()
            // One per line: a code with a line break would turn into two.
            val lines = codes.orEmpty().filterNotNull().map { it.replace('\n', '+').replace('\r', ' ') }
            return RetroNative.setCheats(lines.joinToString("\n"))
        }

        override fun pollCheevos(): String {
            caller.enforce()
            return RetroNative.pollCheevos()
        }

        override fun answerCheevos(id: Int, status: Int, body: ByteArray?) {
            caller.enforce()
            RetroNative.answerCheevos(id, status, body ?: ByteArray(0))
        }

        override fun getCheevos(): String {
            caller.enforce()
            return RetroNative.getCheevos()
        }

        // Custom GPU drivers are not loaded for libretro cores yet.
        override fun setGpuDriver(id: String?, zip: ParcelFileDescriptor?): Boolean {
            caller.enforce()
            zip?.close()
            return false
        }

        override fun saveStateTo(file: ParcelFileDescriptor?): Boolean {
            caller.enforce()
            requireNotNull(file) { "arquivo ausente" }
            // Straight from native code to the file: a Wii state (~180 MB) does
            // not fit the Java heap twice.
            return file.use { RetroNative.saveStateTo(it.fd) }
        }

        override fun loadStateFrom(file: ParcelFileDescriptor?): Boolean {
            caller.enforce()
            requireNotNull(file) { "arquivo ausente" }
            return file.use { RetroNative.loadStateFrom(it.fd) }
        }

        override fun netplayStart(
            players: Int, localPlayer: Int, inputDelay: Int, window: Int,
            state: ParcelFileDescriptor?, sendState: Boolean,
        ): Boolean {
            caller.enforce()
            requireNotNull(state) { "arquivo ausente" }
            return state.use { RetroNative.netplayStart(players, localPlayer, inputDelay, window, it.fd, sendState) }
        }

        override fun netplayStop() {
            caller.enforce()
            RetroNative.netplayStop()
        }

        override fun netplayPush(lines: String?) {
            caller.enforce()
            if (lines != null) RetroNative.netplayPush(lines)
        }

        override fun netplayPull(): String {
            caller.enforce()
            return RetroNative.netplayPull()
        }

        override fun streamAudioStart(): Int {
            caller.enforce()
            return RetroNative.streamAudioStart()
        }

        override fun streamAudioPull(): ByteArray {
            caller.enforce()
            return RetroNative.streamAudioPull()
        }

        override fun streamAudioStop() {
            caller.enforce()
            RetroNative.streamAudioStop()
        }

        override fun addFile(name: String?, file: ParcelFileDescriptor?) {
            caller.enforce()
            requireNotNull(file) { "arquivo ausente" }
            file.use {
                check(name != null && RetroNative.addFile(name, it.fd)) { "arquivo extra recusado: $name" }
            }
        }
    }

    /** The Surface the native side is using (this process's copy, received through the binder). */
    private var currentSurface: Surface? = null

    /**
     * Swaps the Surface and releases the previous one right away. Each setSurface arrives as
     * a new object; the previous one stays connected to the buffer queue until the
     * GC finalizes it, and meanwhile the CPU lock on the new one fails ("already
     * connected"): the image froze about 20 s after pausing from the menu.
     */
    @Synchronized
    /** [use] with a scratch file in the cache, deleted after. */
    private fun <T> throughFile(use: (File) -> T): T {
        val f = File.createTempFile("state", ".tmp", cacheDir)
        try {
            return use(f)
        } finally {
            f.delete()
        }
    }

    private fun replaceSurface(surface: Surface?) {
        val old = currentSurface
        RetroNative.setSurface(surface)
        currentSurface = surface
        if (old !== surface) old?.release()
    }

    /** Copies `assets/system/` to [systemDir] if the APK changed since the last copy. */
    private fun copySystemAssets() {
        val stamp = File(systemDir, ".anyconsole-assets")
        @Suppress("DEPRECATION")
        val version = packageManager.getPackageInfo(packageName, 0).lastUpdateTime.toString()
        if (stamp.isFile && stamp.readText() == version) return
        fun copy(asset: String, to: File) {
            val children = assets.list(asset).orEmpty()
            if (children.isEmpty()) {
                // Empty folder or file: list() can't tell them apart; opening settles it.
                runCatching {
                    assets.open(asset).use { input ->
                        to.parentFile?.mkdirs()
                        to.outputStream().use { input.copyTo(it) }
                    }
                }
                return
            }
            for (c in children) copy("$asset/$c", File(to, c))
        }
        copy("system", systemDir)
        systemDir.mkdirs()
        stamp.writeText(version)
    }

    override fun onBind(intent: Intent?): IBinder = binder

    override fun onUnbind(intent: Intent?): Boolean {
        replaceSurface(null)
        return false
    }

    override fun onDestroy() {
        RetroNative.unload()
        super.onDestroy()
        Process.killProcess(Process.myPid())
    }

    companion object {
        private const val OPTION_DEBUG_CORE = "anyconsole.debug.core"

        /** "a=1;b=2" -> {a: 1, b: 2}. The value may contain "=". */
        fun parsePairs(text: String?): Map<String, String> = text.orEmpty()
            .split(';')
            .map { it.trim() }
            .filter { '=' in it }
            .associate { it.substringBefore('=').trim() to it.substringAfter('=').trim() }
    }
}
