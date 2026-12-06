// SPDX-License-Identifier: MIT
package com.anyconsole.retro

import android.app.Service
import android.content.pm.ApplicationInfo
import android.content.Intent
import android.os.IBinder
import android.os.ParcelFileDescriptor
import android.os.Process
import android.view.Surface
import com.anyconsole.core.CallerCheck
import com.anyconsole.core.ICore
import java.io.File

/**
 * Base de um plugin que roda um core libretro. O plugin só precisa dizer qual
 * .so carregar e declarar o serviço no manifesto (ver cores/mgba):
 *
 * ```
 * class MgbaCoreService : LibretroCoreService() {
 *     override val coreLibrary = "libmgba_libretro.so"
 * }
 * ```
 *
 * Vídeo, áudio, input e saves ficam no adaptador nativo (runtime/retro). Cada
 * plugin roda no próprio processo, que é encerrado no fim da sessão: cores
 * libretro não são confiáveis pra reiniciar dentro do mesmo processo.
 */
abstract class LibretroCoreService : Service() {

    /** Nome do arquivo do core dentro do APK, ex.: "libmgba_libretro.so". */
    protected abstract val coreLibrary: String

    /** BIOS e arquivos de sistema que o usuário fornecer. */
    protected open val systemDir: File get() = File(filesDir, "system")

    /** Saves de bateria (.srm). */
    protected open val saveDir: File get() = File(filesDir, "saves")

    /**
     * Opções libretro com valor nosso, aplicadas antes do load quando o
     * shell não mandou outro valor pra mesma chave. Ex.: o Nestopia liga o
     * filtro NTSC por padrão, que borra a imagem e pesa no celular. As mesmas
     * do `options` do catálogo do Windows (`windows/shell/src/catalog.rs`).
     */
    protected open val defaultOptions: Map<String, String> get() = emptyMap()

    /**
     * Arquivos de sistema que vêm no APK (não são BIOS: fontes, shaders,
     * tabelas do próprio emulador), em `assets/system/`. Copiados pra
     * [systemDir] antes do primeiro jogo e de novo quando o APK muda. Ex.: o
     * Dolphin lê `dolphin-emu/Sys` e o PPSSPP lê `PPSSPP/` da pasta de sistema.
     */
    protected open val hasSystemAssets: Boolean get() = false

    /** Chaves que o shell já definiu nesta sessão (ganham dos padrões). */
    private val shellOptions = java.util.Collections.synchronizedSet(HashSet<String>())

    /**
     * Só em build debuggable: caminho de outro core .so (nos arquivos deste
     * app) pra carregar no lugar de [coreLibrary]. Serve pra testar um core
     * novo sem instalar outro APK. Ver tools/headless/README.md.
     */
    @Volatile private var debugCore: String? = null

    private val debuggable: Boolean
        get() = applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0

    /** Só o shell do AnyConsole pode chamar (o Service é exportado). */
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
            if (hasSystemAssets) copySystemAssets()
            for ((key, value) in defaultOptions) {
                if (key !in shellOptions) RetroNative.setOption(key, value)
            }
            val ok = rom.use {
                RetroNative.load(lib, systemDir.path, saveDir.path, File(cacheDir, "rom").path, it.fd)
            }
            check(ok) { "o core não conseguiu abrir o jogo" }
        }

        override fun setSurface(surface: Surface?) {
            caller.enforce()
            RetroNative.setSurface(surface)
        }

        override fun setInputChannel(channel: ParcelFileDescriptor?) {
            caller.enforce()
            channel?.use { RetroNative.setInputChannel(it.fd) }
        }

        override fun saveState(): ByteArray? {
            caller.enforce()
            return RetroNative.saveState()
        }

        override fun loadState(state: ByteArray?) {
            caller.enforce()
            if (state != null) RetroNative.loadState(state)
        }

        override fun setOption(key: String?, value: String?) {
            caller.enforce()
            if (key == null || value == null) return
            if (key == OPTION_DEBUG_CORE) {
                debugCore = value.takeIf { debuggable && it.startsWith(filesDir.path + "/") && File(it).isFile }
                return
            }
            shellOptions += key
            RetroNative.setOption(key, value)
        }

        override fun addFile(name: String?, file: ParcelFileDescriptor?) {
            caller.enforce()
            requireNotNull(file) { "arquivo ausente" }
            file.use {
                check(name != null && RetroNative.addFile(name, it.fd)) { "arquivo extra recusado: $name" }
            }
        }
    }

    /** Copia `assets/system/` pra [systemDir] se o APK mudou desde a última cópia. */
    private fun copySystemAssets() {
        val stamp = File(systemDir, ".anyconsole-assets")
        @Suppress("DEPRECATION")
        val version = packageManager.getPackageInfo(packageName, 0).lastUpdateTime.toString()
        if (stamp.isFile && stamp.readText() == version) return
        fun copy(asset: String, to: File) {
            val children = assets.list(asset).orEmpty()
            if (children.isEmpty()) {
                // Pasta vazia ou arquivo: list() não diferencia; abrir resolve.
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
        RetroNative.setSurface(null)
        return false
    }

    override fun onDestroy() {
        RetroNative.unload()
        super.onDestroy()
        Process.killProcess(Process.myPid())
    }

    private companion object {
        const val OPTION_DEBUG_CORE = "anyconsole.debug.core"
    }
}
