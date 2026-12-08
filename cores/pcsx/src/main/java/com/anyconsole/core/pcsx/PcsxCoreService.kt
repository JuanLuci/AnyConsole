// SPDX-License-Identifier: MIT
package com.anyconsole.core.pcsx

import com.anyconsole.retro.LibretroCoreService

/** PlayStation through PCSX ReARMed (libretro). */
class PcsxCoreService : LibretroCoreService() {
    override val coreLibrary = "libpcsx_rearmed_libretro.so"
}
