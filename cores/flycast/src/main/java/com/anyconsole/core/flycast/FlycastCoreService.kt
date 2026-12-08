// SPDX-License-Identifier: MIT
package com.anyconsole.core.flycast

import com.anyconsole.retro.LibretroCoreService

/** Dreamcast through Flycast (libretro), with GLES. Runs without a BIOS (HLE); with the user's BIOS in system/dc, it uses it. */
class FlycastCoreService : LibretroCoreService() {
    override val coreLibrary = "libflycast_libretro.so"
}
