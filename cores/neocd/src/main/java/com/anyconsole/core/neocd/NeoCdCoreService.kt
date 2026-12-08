// SPDX-License-Identifier: MIT
package com.anyconsole.core.neocd

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/** Neo Geo CD through NeoCD (libretro). Needs the Neo Geo CD BIOS (front-sp1.bin, top-sp1.bin or neocd.bin, plus 000-lo.lo). */
class NeoCdCoreService : LibretroCoreService() {
    override val coreLibrary = "libneocd_libretro.so"

    // Without the BIOS the core just rejects the game, without saying why.
    override fun prepareSystem() {
        super.prepareSystem()
        val dir = File(systemDir, "neocd").apply { mkdirs() }
        check(dir.listFiles().orEmpty().any { it.isFile }) {
            "Falta a BIOS do Neo Geo CD (front-sp1.bin, top-sp1.bin ou neocd.bin, mais a 000-lo.lo). No AnyConsole, toque em Adicionar e escolha o arquivo da BIOS."
        }
    }
}
