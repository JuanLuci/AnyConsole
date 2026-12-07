// SPDX-License-Identifier: MIT
package com.anyconsole.core.vb

import com.anyconsole.retro.LibretroCoreService

/** Virtual Boy pelo Beetle VB (libretro). */
class VbCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_vb_libretro.so"
}
