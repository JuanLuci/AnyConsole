// SPDX-License-Identifier: MIT
package com.anyconsole.core.wswan

import com.anyconsole.retro.LibretroCoreService

/** WonderSwan and WonderSwan Color through Beetle Cygne (libretro). */
class WswanCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_wswan_libretro.so"
}
