// SPDX-License-Identifier: MIT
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
 * Base de um plugin que roda um core libretro. O plugin só precisa dizer qual
 * .so carregar e declarar o serviço no manifesto (ver cores/mgba):
 *
 * ```
 * class MgbaCoreService : LibretroCoreService() {
 *     override val coreLibrary = "libmgba_libretro.so"
 * }
 * ```
 *
 * O resto vem do `<meta-data>` do serviço: opções com valor nosso
 * ([ICore.META_OPTIONS]) e variáveis de ambiente ([ICore.META_ENV]). O mesmo
 * manifesto vira o `core.json` do pacote baixado pela versão GitHub
 * (tools/package-cores.ps1), então os dois caminhos rodam o core igual.
 *
 * Vídeo, áudio, input e saves ficam no adaptador nativo (runtime/retro). Cada
 * plugin roda no próprio processo, que é encerrado no fim da sessão: cores
 * libretro não são confiáveis pra reiniciar dentro do mesmo processo.
 */
abstract class LibretroCoreService : Service() {

    /** O core: nome do .so dentro do APK (ex.: "libmgba_libretro.so") ou caminho absoluto. */
    protected abstract val coreLibrary: String

    /** BIOS e arquivos de sistema que o usuário fornecer. */
    protected open val systemDir: File get() = File(filesDir, "system")

    /** Saves de bateria (.srm). */
    protected open val saveDir: File get() = File(filesDir, "saves")

    /**
     * Opções libretro com valor nosso, aplicadas antes do load quando o
     * shell não mandou outro valor pra mesma chave. Ex.: o Nestopia liga o
     * filtro NTSC por padrão, que borra a imagem e pesa no celular. Por
     * padrão vêm do [ICore.META_OPTIONS] do serviço.
     */
    protected open val defaultOptions: Map<String, String> get() = parsePairs(serviceMeta?.getString(ICore.META_OPTIONS))

    /** Variáveis de ambiente antes do load; por padrão do [ICore.META_ENV] do serviço. */
    protected open val environment: Map<String, String> get() = parsePairs(serviceMeta?.getString(ICore.META_ENV))

    /**
     * Arquivos de sistema que vêm no APK (não são BIOS: fontes, shaders,
     * tabelas do próprio emulador), em `assets/system/`. Copiados pra
     * [systemDir] antes do primeiro jogo e de novo quando o APK muda. Ex.: o
     * Dolphin lê `dolphin-emu/Sys` e o PPSSPP lê `PPSSPP/` da pasta de sistema.
     */
    protected open val hasSystemAssets: Boolean get() = false

    /**
     * Chave `anyconsole.*` que o adaptador não conhece. Devolve true se tratou
     * (aí ela não vai pro core). Ex.: o serviço do shell escolhe o core por aqui.
     */
    protected open fun onShellOption(key: String, value: String): Boolean = false

    /** Prepara a pasta de sistema antes do load. */
    protected open fun prepareSystem() {
        if (hasSystemAssets) copySystemAssets()
    }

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

    /** O `<meta-data>` deste serviço no manifesto. */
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
            // Uma por linha: um código com quebra de linha viraria dois.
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

        override fun saveStateTo(file: ParcelFileDescriptor?): Boolean {
            caller.enforce()
            requireNotNull(file) { "arquivo ausente" }
            ParcelFileDescriptor.AutoCloseOutputStream(file).use { out ->
                val state = RetroNative.saveState() ?: return false
                out.write(state)
            }
            return true
        }

        override fun loadStateFrom(file: ParcelFileDescriptor?): Boolean {
            caller.enforce()
            requireNotNull(file) { "arquivo ausente" }
            val state = ParcelFileDescriptor.AutoCloseInputStream(file).use { it.readBytes() }
            return RetroNative.loadState(state)
        }

        override fun addFile(name: String?, file: ParcelFileDescriptor?) {
            caller.enforce()
            requireNotNull(file) { "arquivo ausente" }
            file.use {
                check(name != null && RetroNative.addFile(name, it.fd)) { "arquivo extra recusado: $name" }
            }
        }
    }

    /** A Surface que o nativo está usando (cópia deste processo, vinda pelo binder). */
    private var currentSurface: Surface? = null

    /**
     * Troca a Surface e solta a anterior na hora. Cada setSurface chega como
     * um objeto novo; o anterior continua conectado à fila de buffers até o
     * GC finalizá-lo, e enquanto isso o lock da CPU na nova falha ("already
     * connected"): a imagem congelava uns 20 s depois de pausar pelo menu.
     */
    @Synchronized
    private fun replaceSurface(surface: Surface?) {
        val old = currentSurface
        RetroNative.setSurface(surface)
        currentSurface = surface
        if (old !== surface) old?.release()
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

        /** "a=1;b=2" -> {a: 1, b: 2}. O valor pode ter "=". */
        fun parsePairs(text: String?): Map<String, String> = text.orEmpty()
            .split(';')
            .map { it.trim() }
            .filter { '=' in it }
            .associate { it.substringBefore('=').trim() to it.substringAfter('=').trim() }
    }
}
