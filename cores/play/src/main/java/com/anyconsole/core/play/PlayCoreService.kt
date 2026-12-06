// SPDX-License-Identifier: MIT
package com.anyconsole.core.play

import android.system.Os
import com.anyconsole.retro.LibretroCoreService

/** PlayStation 2 pelo Play! (libretro). Roda parte dos jogos sem BIOS. */
class PlayCoreService : LibretroCoreService() {
    override val coreLibrary = "libplay_libretro.so"

    override fun onCreate() {
        super.onCreate()
        // No Android o Play! monta as pastas dele ("Play Data Files": memory
        // cards, configuração) a partir de $EXTERNAL_STORAGE, o /sdcard, que o
        // plugin não pode escrever: a exceção derrubava o processo no
        // retro_init. Fica na pasta de saves do plugin, que o app Arquivos mostra.
        saveDir.mkdirs()
        Os.setenv("EXTERNAL_STORAGE", saveDir.path, true)
    }
}
