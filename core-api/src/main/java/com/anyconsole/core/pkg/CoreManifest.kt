// SPDX-License-Identifier: MIT
package com.anyconsole.core.pkg

import org.json.JSONArray
import org.json.JSONObject

/**
 * O `core.json` de um pacote de core (versão GitHub): o que o plugin APK diz
 * no manifesto, num arquivo. Gerado por tools/package-cores.ps1 a partir do
 * AndroidManifest.xml de cada plugin, então os dois caminhos rodam o core igual.
 */
data class CoreManifest(
    val id: String,
    val name: String,
    val version: String,
    /** Nome do .so dentro de `lib/` no pacote. */
    val library: String,
    /** Cada console que o core abre (o Dolphin abre GameCube e Wii). */
    val services: List<Service>,
    val options: Map<String, String> = emptyMap(),
    val env: Map<String, String> = emptyMap(),
    /** O pacote traz `system/` (fontes, tabelas do emulador) pra copiar na pasta de sistema. */
    val systemAssets: Boolean = false,
    val license: String = "",
    val source: String = "",
) {
    data class Service(val console: String, val extensions: List<String>)

    fun toJson(): JSONObject = JSONObject()
        .put("format", FORMAT)
        .put("id", id)
        .put("name", name)
        .put("version", version)
        .put("library", library)
        .put("services", JSONArray(services.map { JSONObject().put("console", it.console).put("extensions", JSONArray(it.extensions)) }))
        .put("options", JSONObject(options))
        .put("env", JSONObject(env))
        .put("systemAssets", systemAssets)
        .put("license", license)
        .put("source", source)

    companion object {
        const val FORMAT = 1

        private val ID = Regex("[a-z0-9][a-z0-9_-]{0,63}")
        private val LIBRARY = Regex("lib[A-Za-z0-9_.+-]{1,120}\\.so")

        /** Lê e confere: id e nome do .so viram caminho, então só caracteres seguros. */
        fun parse(text: String): CoreManifest {
            val o = JSONObject(text)
            val format = o.optInt("format", FORMAT)
            require(format <= FORMAT) { "core.json no formato $format; este app lê até o $FORMAT" }
            val id = o.getString("id")
            require(ID.matches(id)) { "id de core inválido: $id" }
            val library = o.getString("library")
            require(LIBRARY.matches(library)) { "nome de biblioteca inválido: $library" }
            val services = o.getJSONArray("services").let { a ->
                (0 until a.length()).map { i ->
                    val s = a.getJSONObject(i)
                    Service(s.getString("console"), s.optJSONArray("extensions").strings().map { it.lowercase() })
                }
            }
            require(services.isNotEmpty()) { "core $id sem console" }
            return CoreManifest(
                id = id,
                name = o.optString("name", id),
                version = o.optString("version", ""),
                library = library,
                services = services,
                options = o.optJSONObject("options").stringMap(),
                env = o.optJSONObject("env").stringMap(),
                systemAssets = o.optBoolean("systemAssets", false),
                license = o.optString("license", ""),
                source = o.optString("source", ""),
            )
        }

        fun JSONArray?.strings(): List<String> = if (this == null) emptyList() else (0 until length()).map { getString(it) }

        private fun JSONObject?.stringMap(): Map<String, String> =
            if (this == null) emptyMap() else keys().asSequence().associateWith { getString(it) }
    }
}
