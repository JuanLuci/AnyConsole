// SPDX-License-Identifier: MIT
package com.anyconsole.core.flycast

import com.anyconsole.retro.LibretroCoreService

/** Dreamcast pelo Flycast (libretro), com GLES. Roda sem BIOS (HLE); com a BIOS do usuário em system/dc, usa ela. */
class FlycastCoreService : LibretroCoreService() {
    override val coreLibrary = "libflycast_libretro.so"
}
