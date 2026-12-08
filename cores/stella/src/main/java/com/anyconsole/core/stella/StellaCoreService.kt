// SPDX-License-Identifier: MIT
package com.anyconsole.core.stella

import com.anyconsole.retro.LibretroCoreService

/** Atari 2600 through Stella (libretro). */
class StellaCoreService : LibretroCoreService() {
    override val coreLibrary = "libstella_libretro.so"
}
