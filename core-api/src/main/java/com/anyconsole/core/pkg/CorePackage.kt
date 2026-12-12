// SPDX-License-Identifier: MIT
package com.anyconsole.core.pkg

import java.io.File
import java.io.IOException
import java.util.zip.ZipFile

/**
 * Installs a core package (.zip) into `cores/<id>/`:
 *
 * ```
 * core.json
 * lib/<library>.so
 * system/...        (optional: the emulator's fonts and tables, not BIOS)
 * README.md         (the core's license and where the source code is)
 * ```
 *
 * Extracts into a temporary folder next to it and only swaps at the end, so a
 * broken package or a failure halfway never breaks the core that was already there.
 *
 * MIT, in core-api: it also runs in the core's process (GitHub build), alongside
 * the GPL core, and so it cannot be shell code.
 */
object CorePackage {

    /** Folders of the app that runs downloaded cores (inside `filesDir`). */
    fun coresDir(filesDir: File) = File(filesDir, "cores")

    /** BIOS and system files: one folder for all cores. */
    fun systemDir(filesDir: File) = File(filesDir, "system")

    /** Saves and data of each core. */
    fun saveDir(filesDir: File, id: String) = File(File(filesDir, "saves"), id)

    fun install(zip: File, coresDir: File): CoreManifest {
        coresDir.mkdirs()
        ZipFile(zip).use { z ->
            val manifestEntry = z.getEntry(MANIFEST) ?: throw damaged("no $MANIFEST in the package")
            val manifest = readManifest(z.getInputStream(manifestEntry).bufferedReader().readText())
            val tmp = File(coresDir, ".tmp-${manifest.id}-${System.nanoTime()}")
            try {
                val root = tmp.canonicalFile
                for (e in z.entries()) {
                    val name = e.name
                    if (!safeName(name)) throw damaged("path refused in the package: $name")
                    val out = File(tmp, name)
                    // Check again after resolving (link, "..", case on Windows).
                    if (!out.canonicalFile.path.startsWith(root.path + File.separator)) throw damaged("path outside the package: $name")
                    if (e.isDirectory) {
                        out.mkdirs()
                        continue
                    }
                    out.parentFile?.mkdirs()
                    z.getInputStream(e).use { input -> out.outputStream().use { input.copyTo(it) } }
                }
                if (!File(tmp, "lib/${manifest.library}").isFile) throw damaged("no lib/${manifest.library} in the package")
                swap(tmp, File(coresDir, manifest.id))
                return manifest
            } finally {
                if (tmp.exists()) tmp.deleteRecursively()
            }
        }
    }

    /** A core.json that can't be read means a damaged package, unless it's simply newer than this app. */
    private fun readManifest(text: String): CoreManifest = try {
        CoreManifest.parse(text)
    } catch (e: PackageRejected) {
        throw e
    } catch (e: Exception) {
        throw PackageRejected(PackageRejected.Reason.DAMAGED, "bad $MANIFEST: ${e.message ?: e.javaClass.simpleName}", e)
    }

    private fun damaged(detail: String) = PackageRejected(PackageRejected.Reason.DAMAGED, detail)

    /** The core installed in `cores/<id>`, or null if there is none (or it is broken). */
    fun read(dir: File): CoreManifest? = runCatching {
        val m = CoreManifest.parse(File(dir, MANIFEST).readText())
        m.takeIf { it.id == dir.name && File(dir, "lib/${it.library}").isFile }
    }.getOrNull()

    fun installed(coresDir: File): List<CoreManifest> = coresDir.listFiles()
        .orEmpty()
        .filter { it.isDirectory && !it.name.startsWith('.') }
        .mapNotNull { read(it) }
        .sortedBy { it.name.lowercase() }

    fun remove(coresDir: File, id: String) {
        val dir = File(coresDir, id)
        if (dir.parentFile?.canonicalFile != coresDir.canonicalFile) return
        val trash = File(coresDir, ".old-$id-${System.nanoTime()}")
        if (dir.renameTo(trash)) trash.deleteRecursively()
    }

    /** Only `core.json`, `README.md`, `lib/...` and `system/...`, no "..", backslash or absolute path. */
    fun safeName(name: String): Boolean {
        if (name.isEmpty() || name.startsWith('/') || '\\' in name || ':' in name) return false
        if (name.split('/').any { it == ".." || it == "." }) return false
        return name == MANIFEST || name == NOTICE || name.startsWith("lib/") || name.startsWith("system/")
    }

    /** Swaps the core's folder for the new one; the old one is removed only afterwards. */
    private fun swap(fresh: File, target: File) {
        val old = File(target.parentFile, ".old-${target.name}-${System.nanoTime()}")
        if (target.exists() && !target.renameTo(old)) throw IOException("could not move the old version of ${target.name} away")
        if (!fresh.renameTo(target)) {
            old.renameTo(target)
            throw IOException("could not install ${target.name}")
        }
        old.deleteRecursively()
    }

    const val MANIFEST = "core.json"

    /** The core's license and source code offer, which the GPL requires alongside the binary. */
    const val NOTICE = "README.md"
}
