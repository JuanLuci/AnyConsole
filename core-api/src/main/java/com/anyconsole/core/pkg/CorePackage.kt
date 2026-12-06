// SPDX-License-Identifier: MIT
package com.anyconsole.core.pkg

import java.io.File
import java.io.IOException
import java.util.zip.ZipFile

/**
 * Instala um pacote de core (.zip) em `cores/<id>/`:
 *
 * ```
 * core.json
 * lib/<library>.so
 * system/...        (opcional: fontes e tabelas do emulador, não BIOS)
 * README.md         (licença do core e onde está o código-fonte)
 * ```
 *
 * Extrai numa pasta temporária ao lado e só troca no fim, então um pacote
 * quebrado ou uma falha no meio nunca estraga o core que já estava lá.
 *
 * MIT, no core-api: roda também no processo do core (versão GitHub), junto
 * do core GPL, e por isso não pode ser código do shell.
 */
object CorePackage {

    /** Pastas do app que roda cores baixados (dentro de `filesDir`). */
    fun coresDir(filesDir: File) = File(filesDir, "cores")

    /** BIOS e arquivos de sistema: uma pasta pra todos os cores. */
    fun systemDir(filesDir: File) = File(filesDir, "system")

    /** Saves e dados de cada core. */
    fun saveDir(filesDir: File, id: String) = File(File(filesDir, "saves"), id)

    fun install(zip: File, coresDir: File): CoreManifest {
        coresDir.mkdirs()
        ZipFile(zip).use { z ->
            val manifestEntry = z.getEntry(MANIFEST) ?: throw IOException("pacote sem $MANIFEST")
            val manifest = CoreManifest.parse(z.getInputStream(manifestEntry).bufferedReader().readText())
            val tmp = File(coresDir, ".tmp-${manifest.id}-${System.nanoTime()}")
            try {
                val root = tmp.canonicalFile
                for (e in z.entries()) {
                    val name = e.name
                    if (!safeName(name)) throw IOException("caminho recusado no pacote: $name")
                    val out = File(tmp, name)
                    // Confere de novo depois de resolver (link, "..", maiúsculas no Windows).
                    if (!out.canonicalFile.path.startsWith(root.path + File.separator)) throw IOException("caminho fora do pacote: $name")
                    if (e.isDirectory) {
                        out.mkdirs()
                        continue
                    }
                    out.parentFile?.mkdirs()
                    z.getInputStream(e).use { input -> out.outputStream().use { input.copyTo(it) } }
                }
                if (!File(tmp, "lib/${manifest.library}").isFile) throw IOException("pacote sem lib/${manifest.library}")
                swap(tmp, File(coresDir, manifest.id))
                return manifest
            } finally {
                if (tmp.exists()) tmp.deleteRecursively()
            }
        }
    }

    /** O core instalado em `cores/<id>`, ou null se não houver (ou estiver quebrado). */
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

    /** Só `core.json`, `README.md`, `lib/...` e `system/...`, sem "..", barra invertida nem caminho absoluto. */
    fun safeName(name: String): Boolean {
        if (name.isEmpty() || name.startsWith('/') || '\\' in name || ':' in name) return false
        if (name.split('/').any { it == ".." || it == "." }) return false
        return name == MANIFEST || name == NOTICE || name.startsWith("lib/") || name.startsWith("system/")
    }

    /** Troca a pasta do core pela nova; a antiga vai embora só depois. */
    private fun swap(fresh: File, target: File) {
        val old = File(target.parentFile, ".old-${target.name}-${System.nanoTime()}")
        if (target.exists() && !target.renameTo(old)) throw IOException("não consegui tirar a versão antiga de ${target.name}")
        if (!fresh.renameTo(target)) {
            old.renameTo(target)
            throw IOException("não consegui instalar ${target.name}")
        }
        old.deleteRecursively()
    }

    const val MANIFEST = "core.json"

    /** Licença do core e oferta do código-fonte, que a GPL pede junto do binário. */
    const val NOTICE = "README.md"
}
