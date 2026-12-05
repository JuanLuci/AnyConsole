// SPDX-License-Identifier: MIT
package com.anyconsole.core.gearsystem

import com.anyconsole.retro.LibretroCoreService

/** Master System, Game Gear e SG-1000 pelo Gearsystem (libretro). */
class GearsystemCoreService : LibretroCoreService() {
    override val coreLibrary = "libgearsystem_libretro.so"
}
