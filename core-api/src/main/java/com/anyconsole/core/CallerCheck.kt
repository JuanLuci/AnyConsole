// SPDX-License-Identifier: MIT
package com.anyconsole.core

import android.content.Context
import android.os.Binder
import android.os.Process

/**
 * Rejects calls to the core that do not come from the AnyConsole shell.
 *
 * The core's Service is exported (the shell is another app), so without this
 * any installed app could connect, send files and read save
 * states. The check is by the caller's package name: with the shell
 * installed, no other app can have the same name. A `signature`
 * permission would be stronger, but would rule out cores signed by other
 * people.
 *
 * Call [enforce] at the start of every binder method (the caller's uid
 * only exists during the call).
 */
class CallerCheck(context: Context) {

    private val pm = context.applicationContext.packageManager

    /** Already approved uid: avoids querying the PackageManager on every call. */
    @Volatile private var allowedUid = -1

    fun enforce() {
        val uid = Binder.getCallingUid()
        if (uid == allowedUid || uid == Process.myUid()) return
        val packages = pm.getPackagesForUid(uid).orEmpty()
        if (packages.none { it in SHELL_PACKAGES }) {
            throw SecurityException("the core only serves AnyConsole (uid $uid: ${packages.joinToString()})")
        }
        allowedUid = uid
    }

    companion object {
        /** The shell's packages: Play build and GitHub build. */
        val SHELL_PACKAGES = setOf("com.anyconsole", "com.anyconsole.github")
    }
}
