// SPDX-License-Identifier: MIT
package com.anyconsole.core.swanstation

import com.anyconsole.retro.LibretroCoreService

/** PlayStation pelo SwanStation (libretro). Precisa da BIOS do console na pasta de sistema pra jogos em disco; executáveis (.exe) abrem sem ela. */
class SwanStationCoreService : LibretroCoreService() {
    override val coreLibrary = "libswanstation_libretro.so"

    override val defaultOptions = mapOf(
        "swanstation_GPU_Renderer" to "Software",
    )
}
