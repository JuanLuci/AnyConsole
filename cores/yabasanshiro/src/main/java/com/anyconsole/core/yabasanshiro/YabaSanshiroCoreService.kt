// SPDX-License-Identifier: MIT
package com.anyconsole.core.yabasanshiro

import com.anyconsole.retro.LibretroCoreService

/**
 * Sega Saturn pelo Yaba Sanshiro 2 (libretro): dynarec ARM64 do SH-2 e
 * renderização em GLES3. Precisa da BIOS do Saturn do usuário na pasta de sistema.
 */
class YabaSanshiroCoreService : LibretroCoreService() {
    override val coreLibrary = "libyabasanshiro_libretro.so"
}
