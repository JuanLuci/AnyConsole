// SPDX-License-Identifier: MIT
package com.anyconsole.core.prosystem

import com.anyconsole.retro.LibretroCoreService

/** Atari 7800 pelo ProSystem (libretro). */
class ProSystemCoreService : LibretroCoreService() {
    override val coreLibrary = "libprosystem_libretro.so"
}
