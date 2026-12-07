// SPDX-License-Identifier: MIT
package com.anyconsole.core.mame

import com.anyconsole.retro.LibretroCoreService

/**
 * Arcade pelo MAME (libretro), com o recompilador ARM64 dele e renderização
 * por software. O jogo é o romset (.zip/.7z) inteiro; os romsets de BIOS
 * (neogeo.zip...) ficam em `mame/bios` na pasta de sistema.
 */
class MameCoreService : LibretroCoreService() {
    override val coreLibrary = "libmame_libretro.so"
}
