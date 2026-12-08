// SPDX-License-Identifier: MIT
package com.anyconsole.core.gearcoleco

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/** ColecoVision through Gearcoleco (libretro). Needs the ColecoVision BIOS (colecovision.rom). */
class GearcolecoCoreService : LibretroCoreService() {
    override val coreLibrary = "libgearcoleco_libretro.so"

    // Without the BIOS the core just rejects the game, without saying why.
    override fun prepareSystem() {
        super.prepareSystem()
        val bios = File(systemDir, "colecovision.rom")
        check(bios.isFile) {
            "Falta a BIOS do ColecoVision (colecovision.rom). No AnyConsole, toque em Adicionar e escolha o arquivo da BIOS."
        }
    }
}
