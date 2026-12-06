// SPDX-License-Identifier: MIT
package com.anyconsole.core.mupen64plus

import com.anyconsole.retro.LibretroCoreService

/** Nintendo 64 pelo Mupen64Plus-Next (libretro, build GLES 3). */
class Mupen64PlusCoreService : LibretroCoreService() {
    override val coreLibrary = "libmupen64plus_next_gles3_libretro.so"
}
