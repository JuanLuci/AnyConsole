// SPDX-License-Identifier: MIT
package com.anyconsole.core.armsx2

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/**
 * PlayStation 2 pelo core libretro do ARMSX2 (fork do PCSX2 pra ARM, com
 * recompiladores arm64 nativos). Só Vulkan. Precisa da BIOS do usuário em
 * system/pcsx2/bios; a pasta resources do emulador vem no APK.
 */
class Armsx2CoreService : LibretroCoreService() {
    override val coreLibrary = "libarmsx2_libretro.so"

    override val hasSystemAssets = true

    // Sem BIOS o core só recusa o jogo, sem dizer por quê.
    override fun prepareSystem() {
        super.prepareSystem()
        val bios = File(systemDir, "pcsx2/bios").apply { mkdirs() }
        check(bios.listFiles().orEmpty().any { it.isFile }) {
            "Falta a BIOS do PS2. No AnyConsole, toque em Adicionar e escolha o arquivo da BIOS " +
                "do seu console (pode estar em .zip ou .7z)."
        }
    }
}
