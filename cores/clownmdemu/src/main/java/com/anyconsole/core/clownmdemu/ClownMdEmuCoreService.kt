// SPDX-License-Identifier: MIT
package com.anyconsole.core.clownmdemu

import com.anyconsole.retro.LibretroCoreService

/** Mega CD through ClownMDEmu (libretro). */
class ClownMdEmuCoreService : LibretroCoreService() {
    override val coreLibrary = "libclownmdemu_libretro.so"
}
