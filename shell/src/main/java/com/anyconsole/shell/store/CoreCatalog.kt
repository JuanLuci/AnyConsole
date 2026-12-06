package com.anyconsole.shell.store

import com.anyconsole.core.pkg.CoreManifest.Companion.strings
import org.json.JSONObject

/**
 * A lista de cores pra baixar (`catalog.json`, ao lado dos pacotes na
 * release). Gerada por tools/package-cores.ps1.
 */
data class CoreCatalog(val cores: List<Entry>) {

    data class Entry(
        val id: String,
        val name: String,
        val version: String,
        /** Nome do .zip, relativo ao catálogo. */
        val file: String,
        val sha256: String,
        val size: Long,
        val consoles: List<String>,
        val license: String = "",
    )

    companion object {
        private val FILE = Regex("[A-Za-z0-9_.+-]{1,128}\\.zip")
        private val SHA = Regex("[0-9a-f]{64}")

        fun parse(text: String): CoreCatalog {
            val o = JSONObject(text)
            val a = o.getJSONArray("cores")
            val cores = (0 until a.length()).mapNotNull { i ->
                val c = a.getJSONObject(i)
                val file = c.getString("file")
                val sha = c.getString("sha256").lowercase()
                // Entrada esquisita fica de fora em vez de derrubar a lista toda.
                if (!FILE.matches(file) || !SHA.matches(sha)) return@mapNotNull null
                Entry(
                    id = c.getString("id"),
                    name = c.optString("name", c.getString("id")),
                    version = c.optString("version", ""),
                    file = file,
                    sha256 = sha,
                    size = c.optLong("size", -1),
                    consoles = c.optJSONArray("consoles").strings(),
                    license = c.optString("license", ""),
                )
            }
            return CoreCatalog(cores)
        }

        /** Endereço do pacote: no mesmo lugar do catálogo. */
        fun resolve(catalogUrl: String, file: String): String = catalogUrl.substringBeforeLast('/') + "/" + file
    }
}
