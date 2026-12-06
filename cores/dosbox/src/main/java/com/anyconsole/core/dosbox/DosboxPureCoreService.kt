// SPDX-License-Identifier: MIT
package com.anyconsole.core.dosbox

import com.anyconsole.retro.LibretroCoreService

/** DOS pelo DOSBox Pure (libretro). */
class DosboxPureCoreService : LibretroCoreService() {
    override val coreLibrary = "libdosbox_pure_libretro.so"

    // O DOSBox Pure monta a pasta do jogo como drive C: pelo sistema de
    // arquivos normal, sem a VFS: o caminho virtual da ROM aparece vazio
    // ("Illegal command"). Com isto a ROM (e os extras) vão copiados.
    override val defaultOptions = mapOf("anyconsole.copy_rom" to "on")
}
