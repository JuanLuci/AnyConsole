// SPDX-License-Identifier: MIT
package com.anyconsole.core.play

import com.anyconsole.retro.LibretroCoreService

/** PlayStation 2 through Play! (libretro). Runs some games without a BIOS. The data folder is set by the variable in the manifest. */
class PlayCoreService : LibretroCoreService() {
    override val coreLibrary = "libplay_libretro.so"
}
