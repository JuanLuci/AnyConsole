// SPDX-License-Identifier: MIT
package com.anyconsole.core.dolphin

import com.anyconsole.retro.LibretroCoreService

/** GameCube pelo Dolphin (libretro). O mesmo .so do Wii; o serviço só muda o console. */
class DolphinGcCoreService : LibretroCoreService() {
    override val coreLibrary = "libdolphin_libretro.so"

    override val hasSystemAssets = true
}
