// SPDX-License-Identifier: MIT
package com.anyconsole.core.wswan

import com.anyconsole.retro.LibretroCoreService

/** WonderSwan e WonderSwan Color pelo Beetle Cygne (libretro). */
class WswanCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_wswan_libretro.so"
}
