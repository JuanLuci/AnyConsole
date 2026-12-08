// SPDX-License-Identifier: MIT
package com.anyconsole.core.saturn

import com.anyconsole.retro.LibretroCoreService

/** Sega Saturn through Beetle Saturn (libretro, software rendering). Needs the user's BIOS in the system folder. */
class SaturnCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_saturn_libretro.so"
}
