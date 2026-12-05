// SPDX-License-Identifier: MIT
package com.anyconsole.core.sameboy

import com.anyconsole.retro.LibretroCoreService

/** Game Boy e Game Boy Color pelo SameBoy (libretro). */
class SameBoyCoreService : LibretroCoreService() {
    override val coreLibrary = "libsameboy_libretro.so"
}
