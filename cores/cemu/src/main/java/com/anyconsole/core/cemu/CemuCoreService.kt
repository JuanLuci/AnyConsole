// SPDX-License-Identifier: MIT
package com.anyconsole.core.cemu

import com.anyconsole.retro.LibretroCoreService

/** Wii U through Cemu (libretro), with Vulkan. Encrypted titles need keys.txt in system/Cemu. */
class CemuCoreService : LibretroCoreService() {
    override val coreLibrary = "libcemu_libretro.so"
}
