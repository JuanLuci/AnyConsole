// SPDX-License-Identifier: MIT
package com.anyconsole.core.pcfx

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/** PC-FX pelo Beetle PC-FX (libretro). Precisa da BIOS do PC-FX (pcfx.rom). */
class PcfxCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_pcfx_libretro.so"

    // Sem BIOS o core só recusa o jogo, sem dizer por quê.
    override fun prepareSystem() {
        super.prepareSystem()
        val bios = File(systemDir, "pcfx.rom")
        check(bios.isFile) {
            "Falta a BIOS do PC-FX (pcfx.rom). No AnyConsole, toque em Adicionar e escolha o arquivo da BIOS."
        }
    }
}
