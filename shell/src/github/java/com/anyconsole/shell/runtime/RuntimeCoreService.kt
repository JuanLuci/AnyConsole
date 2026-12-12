// SPDX-License-Identifier: MIT
package com.anyconsole.shell.runtime

import com.anyconsole.core.ICore
import com.anyconsole.retro.LibretroCoreService
import com.anyconsole.core.pkg.CoreManifest
import com.anyconsole.core.pkg.CorePackage
import java.io.File

/**
 * Runs a downloaded core (GitHub version) in the app's `:core` process: the
 * UI never loads the core, just like the APK plugins, which run in their own
 * process. It only uses MIT and MPL 2.0 code (this file, core-api, libretro-host):
 * nothing from the shell runs alongside the GPL core. The shell picks which one with [ICore.OPTION_RUNTIME_CORE] before
 * the load; the rest (options, variables, system files) comes from core.json.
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

    /** Copies the package's `system/` to the system folder when the package changes. */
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
