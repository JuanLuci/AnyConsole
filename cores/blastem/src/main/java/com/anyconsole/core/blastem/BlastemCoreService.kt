// SPDX-License-Identifier: MIT
package com.anyconsole.core.blastem

import com.anyconsole.retro.LibretroCoreService

/** Mega Drive / Genesis pelo BlastEm (libretro). */
class BlastemCoreService : LibretroCoreService() {
    override val coreLibrary = "libblastem_libretro.so"
}
