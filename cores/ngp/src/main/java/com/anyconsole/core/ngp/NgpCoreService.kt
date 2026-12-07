// SPDX-License-Identifier: MIT
package com.anyconsole.core.ngp

import com.anyconsole.retro.LibretroCoreService

/** Neo Geo Pocket e Pocket Color pelo Beetle NGP (libretro). */
class NgpCoreService : LibretroCoreService() {
    override val coreLibrary = "libmednafen_ngp_libretro.so"
}
