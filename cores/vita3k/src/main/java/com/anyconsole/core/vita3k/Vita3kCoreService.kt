// SPDX-License-Identifier: MIT
package com.anyconsole.core.vita3k

import com.anyconsole.retro.LibretroCoreService

/** PS Vita through Vita3K (libretro), with Vulkan. Needs the Vita firmware in system/vita3k. */
class Vita3kCoreService : LibretroCoreService() {
    override val coreLibrary = "libvita3k_libretro.so"
}
