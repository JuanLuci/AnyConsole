// SPDX-License-Identifier: MIT
package com.anyconsole.core

import android.content.Context
import android.os.Binder
import android.os.Process

/**
 * Recusa chamadas ao core que não venham do shell do AnyConsole.
 *
 * O Service do core é exportado (o shell é outro app), então sem isto
 * qualquer app instalado poderia se conectar, mandar arquivos e ler save
 * states. A checagem é pelo nome do pacote de quem chama: com o shell
 * instalado, nenhum outro app pode ter o mesmo nome. Uma permissão
 * `signature` seria mais forte, mas impediria cores assinados por outras
 * pessoas.
 *
 * Chame [enforce] no começo de cada método do binder (o uid de quem chama
 * só existe durante a chamada).
 */
class CallerCheck(context: Context) {

    private val pm = context.applicationContext.packageManager

    /** uid já aprovado: evita consultar o PackageManager a cada chamada. */
    @Volatile private var allowedUid = -1

    fun enforce() {
        val uid = Binder.getCallingUid()
        if (uid == allowedUid || uid == Process.myUid()) return
        val packages = pm.getPackagesForUid(uid).orEmpty()
        if (packages.none { it in SHELL_PACKAGES }) {
            throw SecurityException("o core só atende o AnyConsole (uid $uid: ${packages.joinToString()})")
        }
        allowedUid = uid
    }

    companion object {
        /** Os pacotes do shell: versão da Play e versão do GitHub. */
        val SHELL_PACKAGES = setOf("com.anyconsole", "com.anyconsole.github")
    }
}
