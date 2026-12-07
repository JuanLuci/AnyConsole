// SPDX-License-Identifier: MIT
package com.anyconsole.core.lrps2

import com.anyconsole.retro.LibretroCoreService
import java.io.File

/** PlayStation 2 pelo LRPS2 (fork libretro do PCSX2). Precisa da BIOS do usuário em system/pcsx2/bios. */
class Lrps2CoreService : LibretroCoreService() {
    override val coreLibrary = "libpcsx2_libretro.so"

    // Sem BIOS o core só recusa o jogo, sem dizer por quê.
    override fun prepareSystem() {
        super.prepareSystem()
        val bios = File(systemDir, "pcsx2/bios").apply { mkdirs() }
        check(bios.listFiles().orEmpty().any { it.isFile }) {
            "Falta a BIOS do PS2. Copie o arquivo da BIOS (do seu console) pra pasta " +
                "system/pcsx2/bios do LRPS2: app Arquivos > AnyConsole > Apps de core > AnyConsole LRPS2."
        }
    }
}
