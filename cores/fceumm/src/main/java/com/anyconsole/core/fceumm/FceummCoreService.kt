// SPDX-License-Identifier: MIT
package com.anyconsole.core.fceumm

import com.anyconsole.retro.LibretroCoreService

/** NES e Famicom pelo FCEUmm (libretro). */
class FceummCoreService : LibretroCoreService() {
    override val coreLibrary = "libfceumm_libretro.so"
}
