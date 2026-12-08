// SPDX-License-Identifier: MIT
package com.anyconsole.core.rpcs3

import com.anyconsole.retro.LibretroCoreService

/** PS3 through RPCS3 (libretro), with Vulkan. Needs PS3UPDAT.PUP in the system folder. */
class Rpcs3CoreService : LibretroCoreService() {
    override val coreLibrary = "librpcs3_libretro.so"
}
