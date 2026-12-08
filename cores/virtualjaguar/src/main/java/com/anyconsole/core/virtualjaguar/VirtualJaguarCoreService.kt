// SPDX-License-Identifier: MIT
package com.anyconsole.core.virtualjaguar

import com.anyconsole.retro.LibretroCoreService

/** Atari Jaguar through Virtual Jaguar (libretro). */
class VirtualJaguarCoreService : LibretroCoreService() {
    override val coreLibrary = "libvirtualjaguar_libretro.so"
}
