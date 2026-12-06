package com.anyconsole.shell

import android.content.Context
import com.anyconsole.core.AppFilesProvider

/**
 * O armazenamento do AnyConsole no app Arquivos do Android (como o Termux):
 * uma pasta `games` pra copiar jogos pra dentro do app, que depois entram
 * pela opção "Pasta" da biblioteca. As BIOS ficam no local de cada core.
 */
class ShellFilesProvider : AppFilesProvider() {
    override val folders = listOf("games")

    override fun summary(context: Context): String = context.getString(R.string.files_summary)
}
