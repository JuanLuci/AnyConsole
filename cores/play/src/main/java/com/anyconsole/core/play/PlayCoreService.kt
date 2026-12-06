// SPDX-License-Identifier: MIT
package com.anyconsole.core.play

import com.anyconsole.retro.LibretroCoreService

/** PlayStation 2 pelo Play! (libretro). Roda parte dos jogos sem BIOS. */
class PlayCoreService : LibretroCoreService() {
    override val coreLibrary = "libplay_libretro.so"
}
