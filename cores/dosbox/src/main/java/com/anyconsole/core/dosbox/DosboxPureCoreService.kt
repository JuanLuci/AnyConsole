// SPDX-License-Identifier: MIT
package com.anyconsole.core.dosbox

import com.anyconsole.retro.LibretroCoreService

/** DOS pelo DOSBox Pure (libretro). Opções padrão no manifesto. */
class DosboxPureCoreService : LibretroCoreService() {
    override val coreLibrary = "libdosbox_pure_libretro.so"
}
