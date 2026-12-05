// SPDX-License-Identifier: MIT
package com.anyconsole.core.nestopia

import com.anyconsole.retro.LibretroCoreService

/** NES e Famicom Disk System pelo Nestopia UE (libretro). */
class NestopiaCoreService : LibretroCoreService() {
    override val coreLibrary = "libnestopia_libretro.so"

    override val defaultOptions = mapOf(
        "nestopia_blargg_ntsc_filter" to "disabled",
    )
}
