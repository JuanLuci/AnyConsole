// SPDX-License-Identifier: MIT
package com.anyconsole.core.sameboy

import com.anyconsole.retro.LibretroCoreService

/** Game Boy and Game Boy Color through SameBoy (libretro). */
class SameBoyCoreService : LibretroCoreService() {
    override val coreLibrary = "libsameboy_libretro.so"
}
