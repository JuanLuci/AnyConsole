// SPDX-License-Identifier: MIT
package com.anyconsole.core.pcefast

import com.anyconsole.retro.LibretroCoreService

/** PC Engine and TurboGrafx-16 through Beetle PCE Fast (libretro). */
class PceFastCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_pce_fast_libretro.so"
}
