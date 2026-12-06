// SPDX-License-Identifier: MIT
package com.anyconsole.core.dolphin

import com.anyconsole.retro.LibretroCoreService

/** Wii pelo Dolphin (libretro). O mesmo .so do GameCube; o serviço só muda o console. */
class DolphinWiiCoreService : LibretroCoreService() {
    override val coreLibrary = "libdolphin_libretro.so"

    override val hasSystemAssets = true
}
