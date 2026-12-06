// SPDX-License-Identifier: MIT
package com.anyconsole.core.lrps2

import com.anyconsole.retro.LibretroCoreService

/** PlayStation 2 pelo LRPS2 (fork libretro do PCSX2). Precisa da BIOS do usuário em system/pcsx2/bios. */
class Lrps2CoreService : LibretroCoreService() {
    override val coreLibrary = "libpcsx2_libretro.so"
}
