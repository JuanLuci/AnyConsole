// SPDX-License-Identifier: MIT
package com.anyconsole.core.ppsspp

import com.anyconsole.retro.LibretroCoreService

/** PSP pelo PPSSPP (libretro), com GLES. As fontes e tabelas do PPSSPP vêm no APK (assets/system/PPSSPP). */
class PpssppCoreService : LibretroCoreService() {
    override val coreLibrary = "libppsspp_libretro.so"

    override val hasSystemAssets = true
}
