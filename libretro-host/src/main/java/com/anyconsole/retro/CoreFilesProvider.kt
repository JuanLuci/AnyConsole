// SPDX-License-Identifier: MIT
package com.anyconsole.retro

import android.content.Context
import com.anyconsole.core.AppFilesProvider

/**
 * Os arquivos do plugin no app Arquivos do Android: `system` (BIOS e o que o
 * core lê da pasta de sistema) e `saves`. Declarado no manifesto deste módulo,
 * então todo plugin libretro ganha o seu.
 */
class CoreFilesProvider : AppFilesProvider() {
    override val folders = listOf("system", "saves")

    override fun summary(context: Context): String = context.getString(R.string.anyconsole_core_files_summary)
}
