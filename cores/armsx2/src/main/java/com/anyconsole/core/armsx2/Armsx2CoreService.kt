// SPDX-License-Identifier: MIT
package com.anyconsole.core.armsx2

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/**
 * PlayStation 2 through the ARMSX2 libretro core (a PCSX2 fork for ARM, with
 * native arm64 recompilers). Vulkan only. Needs the user's BIOS in
 * system/pcsx2/bios; the emulator's resources folder ships in the APK.
 */
class Armsx2CoreService : LibretroCoreService() {
    override val coreLibrary = "libarmsx2_libretro.so"

    override val hasSystemAssets = true

    // Without the BIOS the core just rejects the game, without saying why.
    override fun prepareSystem() {
        super.prepareSystem()
        val bios = File(systemDir, "pcsx2/bios").apply { mkdirs() }
        check(bios.listFiles().orEmpty().any { it.isFile }) {
            "Falta a BIOS do PS2. No AnyConsole, toque em Adicionar e escolha o arquivo da BIOS " +
                "do seu console (pode estar em .zip ou .7z)."
        }
    }
}
