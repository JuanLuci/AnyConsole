// SPDX-License-Identifier: MIT
package com.anyconsole.core.ppsspp

import com.anyconsole.retro.LibretroCoreService

/** PSP through PPSSPP (libretro), with GLES. PPSSPP's fonts and tables ship in the APK (assets/system/PPSSPP). */
class PpssppCoreService : LibretroCoreService() {
    override val coreLibrary = "libppsspp_libretro.so"

    override val hasSystemAssets = true
}
