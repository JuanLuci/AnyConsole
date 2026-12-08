// SPDX-License-Identifier: MIT
package com.anyconsole.core.nestopia

import com.anyconsole.retro.LibretroCoreService

/** NES and Famicom Disk System through Nestopia UE (libretro). Default options in the manifest. */
class NestopiaCoreService : LibretroCoreService() {
    override val coreLibrary = "libnestopia_libretro.so"
}
