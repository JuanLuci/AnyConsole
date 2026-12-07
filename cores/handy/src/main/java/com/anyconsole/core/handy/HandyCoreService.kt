// SPDX-License-Identifier: MIT
package com.anyconsole.core.handy

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/** Atari Lynx pelo Handy (libretro). Precisa da BIOS do Atari Lynx (lynxboot.img). */
class HandyCoreService : LibretroCoreService() {
    override val coreLibrary = "libhandy_libretro.so"

    // Sem BIOS o core só recusa o jogo, sem dizer por quê.
    override fun prepareSystem() {
        super.prepareSystem()
        val bios = File(systemDir, "lynxboot.img")
        check(bios.isFile) {
            "Falta a BIOS do Atari Lynx (lynxboot.img). No AnyConsole, toque em Adicionar e escolha o arquivo da BIOS."
        }
    }
}
