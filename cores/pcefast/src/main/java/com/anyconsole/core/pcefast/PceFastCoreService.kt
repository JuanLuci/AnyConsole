// SPDX-License-Identifier: MIT
package com.anyconsole.core.pcefast

import com.anyconsole.retro.LibretroCoreService

/** PC Engine e TurboGrafx-16 pelo Beetle PCE Fast (libretro). */
class PceFastCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_pce_fast_libretro.so"
}
