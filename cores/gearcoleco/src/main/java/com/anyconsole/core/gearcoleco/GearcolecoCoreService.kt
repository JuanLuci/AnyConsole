// SPDX-License-Identifier: MIT
package com.anyconsole.core.gearcoleco

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/** ColecoVision pelo Gearcoleco (libretro). Precisa da BIOS do ColecoVision (colecovision.rom). */
class GearcolecoCoreService : LibretroCoreService() {
    override val coreLibrary = "libgearcoleco_libretro.so"

    // Sem BIOS o core só recusa o jogo, sem dizer por quê.
    override fun prepareSystem() {
        super.prepareSystem()
        val bios = File(systemDir, "colecovision.rom")
        check(bios.isFile) {
            "Falta a BIOS do ColecoVision (colecovision.rom). No AnyConsole, toque em Adicionar e escolha o arquivo da BIOS."
        }
    }
}
