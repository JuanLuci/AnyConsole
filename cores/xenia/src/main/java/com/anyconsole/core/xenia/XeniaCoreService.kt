// SPDX-License-Identifier: MIT
package com.anyconsole.core.xenia

import com.anyconsole.retro.LibretroCoreService

/** Xbox 360 through Xenia Edge (libretro), with Vulkan. No BIOS. */
class XeniaCoreService : LibretroCoreService() {
    override val coreLibrary = "libxenia_edge_libretro.so"
}
