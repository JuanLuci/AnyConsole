// SPDX-License-Identifier: MIT
package com.anyconsole.core.fceumm

import com.anyconsole.retro.LibretroCoreService

/** NES and Famicom through FCEUmm (libretro). */
class FceummCoreService : LibretroCoreService() {
    override val coreLibrary = "libfceumm_libretro.so"
}
