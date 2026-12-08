// SPDX-License-Identifier: MIT
package com.anyconsole.core.yabasanshiro

import com.anyconsole.retro.LibretroCoreService

/**
 * Sega Saturn through Yaba Sanshiro 2 (libretro): ARM64 SH-2 dynarec and
 * GLES3 rendering. Needs the user's Saturn BIOS in the system folder.
 */
class YabaSanshiroCoreService : LibretroCoreService() {
    override val coreLibrary = "libyabasanshiro_libretro.so"
}
