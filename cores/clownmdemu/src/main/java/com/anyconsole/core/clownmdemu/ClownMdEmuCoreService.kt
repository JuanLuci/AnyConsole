// SPDX-License-Identifier: MIT
package com.anyconsole.core.clownmdemu

import com.anyconsole.retro.LibretroCoreService

/** Mega CD pelo ClownMDEmu (libretro). */
class ClownMdEmuCoreService : LibretroCoreService() {
    override val coreLibrary = "libclownmdemu_libretro.so"
}
