// SPDX-License-Identifier: MIT
package com.anyconsole.core.bsnes

import com.anyconsole.retro.LibretroCoreService

/** Super Nintendo through bsnes (libretro). */
class BsnesCoreService : LibretroCoreService() {
    override val coreLibrary = "libbsnes_libretro.so"
}
