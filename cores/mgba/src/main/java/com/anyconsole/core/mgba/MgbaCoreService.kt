// SPDX-License-Identifier: MIT
package com.anyconsole.core.mgba

import com.anyconsole.retro.LibretroCoreService

/** Game Boy Advance, Game Boy and Game Boy Color through mGBA (libretro). */
class MgbaCoreService : LibretroCoreService() {
    override val coreLibrary = "libmgba_libretro.so"
}
