// SPDX-License-Identifier: MIT
package com.anyconsole.core.mame

import com.anyconsole.retro.LibretroCoreService

/**
 * Arcade through MAME (libretro), with its ARM64 recompiler and software
 * rendering. The game is the whole romset (.zip/.7z); the BIOS romsets
 * (neogeo.zip...) go in `mame/bios` in the system folder.
 */
class MameCoreService : LibretroCoreService() {
    override val coreLibrary = "libmame_libretro.so"
}
