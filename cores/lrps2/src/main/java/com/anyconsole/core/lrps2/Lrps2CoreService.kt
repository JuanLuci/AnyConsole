// SPDX-License-Identifier: MIT
package com.anyconsole.core.lrps2

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/** PlayStation 2 through LRPS2 (libretro fork of PCSX2). Needs the user's BIOS in system/pcsx2/bios. */
class Lrps2CoreService : LibretroCoreService() {
    override val coreLibrary = "libpcsx2_libretro.so"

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
