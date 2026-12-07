// SPDX-License-Identifier: MIT
package com.anyconsole.core.pokemini

import com.anyconsole.retro.LibretroCoreService

/** Pokémon mini pelo PokeMini (libretro). */
class PokeMiniCoreService : LibretroCoreService() {
    override val coreLibrary = "libpokemini_libretro.so"
}
