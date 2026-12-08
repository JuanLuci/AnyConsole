// SPDX-License-Identifier: MIT
package com.anyconsole.core.dolphin

import com.anyconsole.retro.LibretroCoreService

/** GameCube through Dolphin (libretro). Same .so as the Wii; the service only changes the console. */
class DolphinGcCoreService : LibretroCoreService() {
    override val coreLibrary = "libdolphin_libretro.so"

    override val hasSystemAssets = true
}
