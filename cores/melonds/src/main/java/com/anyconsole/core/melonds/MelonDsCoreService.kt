// SPDX-License-Identifier: MIT
package com.anyconsole.core.melonds

import com.anyconsole.retro.LibretroCoreService

/** Nintendo DS pelo melonDS (libretro). */
class MelonDsCoreService : LibretroCoreService() {
    override val coreLibrary = "libmelonds_libretro.so"
}
