// SPDX-License-Identifier: MIT
package com.anyconsole.core.swanstation

import com.anyconsole.retro.LibretroCoreService

/** PlayStation through SwanStation (libretro). Needs the console's BIOS in the system folder for disc games; executables (.exe) open without it. Default options in the manifest. */
class SwanStationCoreService : LibretroCoreService() {
    override val coreLibrary = "libswanstation_libretro.so"
}
