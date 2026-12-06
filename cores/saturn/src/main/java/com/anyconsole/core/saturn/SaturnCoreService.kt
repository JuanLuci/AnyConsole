// SPDX-License-Identifier: MIT
package com.anyconsole.core.saturn

import com.anyconsole.retro.LibretroCoreService

/** Sega Saturn pelo Beetle Saturn (libretro, renderização por software). Precisa da BIOS do usuário na pasta de sistema. */
class SaturnCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_saturn_libretro.so"
}
