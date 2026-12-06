// SPDX-License-Identifier: MIT
package com.anyconsole.shell.runtime

import com.anyconsole.core.ICore
import com.anyconsole.retro.LibretroCoreService
import com.anyconsole.core.pkg.CoreManifest
import com.anyconsole.core.pkg.CorePackage
import java.io.File

/**
 * Roda um core baixado (versão GitHub), no processo `:core` do app: a
 * interface nunca carrega o core, igual aos plugins APK, que rodam no
 * processo deles. Só usa código MIT (este arquivo, libretro-host, core-api):
 * nada do shell roda junto do core GPL. O shell escolhe qual com [ICore.OPTION_RUNTIME_CORE] antes
 * do load; o resto (opções, variáveis, arquivos de sistema) vem do core.json.
 */
class RuntimeCoreService : LibretroCoreService() {

    @Volatile private var manifest: CoreManifest? = null

    private val current: CoreManifest
        get() = checkNotNull(manifest) { "nenhum core escolhido (${ICore.OPTION_RUNTIME_CORE})" }

    private val packageDir: File get() = File(CorePackage.coresDir(filesDir), current.id)

    override val coreLibrary: String get() = File(packageDir, "lib/${current.library}").path

    override val systemDir: File get() = CorePackage.systemDir(filesDir)

    override val saveDir: File get() = CorePackage.saveDir(filesDir, current.id)

    override val defaultOptions: Map<String, String> get() = current.options

    override val environment: Map<String, String> get() = current.env

    override fun onShellOption(key: String, value: String): Boolean {
        if (key != ICore.OPTION_RUNTIME_CORE) return false
        manifest = CorePackage.read(File(CorePackage.coresDir(filesDir), value)) ?: error("core $value não instalado")
        return true
    }

    /** Copia o `system/` do pacote pra pasta de sistema quando o pacote muda. */
    override fun prepareSystem() {
        val m = current
        if (!m.systemAssets) return
        val from = File(packageDir, "system")
        val stamp = File(systemDir, ".anyconsole-${m.id}")
        val version = "${m.version}/${File(packageDir, CorePackage.MANIFEST).lastModified()}"
        if (stamp.isFile && stamp.readText() == version) return
        from.copyRecursively(systemDir, overwrite = true)
        stamp.writeText(version)
    }
}
