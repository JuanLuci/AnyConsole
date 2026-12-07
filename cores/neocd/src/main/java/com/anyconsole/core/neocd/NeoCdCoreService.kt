// SPDX-License-Identifier: MIT
package com.anyconsole.core.neocd

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/** Neo Geo CD pelo NeoCD (libretro). Precisa da BIOS do Neo Geo CD (front-sp1.bin, top-sp1.bin ou neocd.bin, mais a 000-lo.lo). */
class NeoCdCoreService : LibretroCoreService() {
    override val coreLibrary = "libneocd_libretro.so"

    // Sem BIOS o core só recusa o jogo, sem dizer por quê.
    override fun prepareSystem() {
        super.prepareSystem()
        val dir = File(systemDir, "neocd").apply { mkdirs() }
        check(dir.listFiles().orEmpty().any { it.isFile }) {
            "Falta a BIOS do Neo Geo CD (front-sp1.bin, top-sp1.bin ou neocd.bin, mais a 000-lo.lo). No AnyConsole, toque em Adicionar e escolha o arquivo da BIOS."
        }
    }
}
