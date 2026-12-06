// SPDX-License-Identifier: MIT
package com.anyconsole.core.nestopia

import com.anyconsole.retro.LibretroCoreService

/** NES e Famicom Disk System pelo Nestopia UE (libretro). Opções padrão no manifesto. */
class NestopiaCoreService : LibretroCoreService() {
    override val coreLibrary = "libnestopia_libretro.so"
}
