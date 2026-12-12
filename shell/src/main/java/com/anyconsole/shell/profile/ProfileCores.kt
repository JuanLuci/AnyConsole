package com.anyconsole.shell.profile

/** Which core the rules see: the id they use in `match.core`. */
object ProfileCores {

    /** Packages of our own plugin cores. The older name is still installed on phones. */
    private val PREFIXES = listOf("works.emucore.", "com.anyconsole.core.")

    /**
     * A downloaded core's [runtimeId] is already the catalog id. A plugin APK is ours when its
     * [packageName] is one of [PREFIXES] plus a single segment: works.emucore.dolphin is dolphin.
     * Anything else, works.emucore.dolphin.beta included, is a third-party core whose options
     * may differ, so it gets null: no profile.
     */
    fun id(runtimeId: String?, packageName: String?): String? {
        if (runtimeId != null) return runtimeId.takeIf { it.isNotEmpty() }
        val pkg = packageName ?: return null
        val prefix = PREFIXES.firstOrNull { pkg.startsWith(it) } ?: return null
        return pkg.removePrefix(prefix).takeIf { it.isNotEmpty() && '.' !in it }
    }
}
