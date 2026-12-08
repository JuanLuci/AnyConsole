// SPDX-License-Identifier: MIT
package com.anyconsole.core.dosbox

import com.anyconsole.retro.LibretroCoreService

/** DOS through DOSBox Pure (libretro). Default options in the manifest. */
class DosboxPureCoreService : LibretroCoreService() {
    override val coreLibrary = "libdosbox_pure_libretro.so"
}
