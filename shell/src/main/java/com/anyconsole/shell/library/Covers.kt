package com.anyconsole.shell.library

import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * Capas automáticas do acervo do libretro (thumbnails.libretro.com): a capa
 * de um jogo fica em `<sistema>/Named_Boxarts/<nome No-Intro>.png`, e o nome
 * do arquivo da ROM costuma ser esse nome ("Super Mario World (USA).sfc").
 *
 * Só o que precisa de rede é [download]; o resto dá pra testar no PC.
 */
object Covers {

    private const val BASE = "https://thumbnails.libretro.com/"

    /** Pasta do sistema no acervo, por console nosso. */
    private val SYSTEMS = mapOf(
        "nes" to "Nintendo - Nintendo Entertainment System",
        "snes" to "Nintendo - Super Nintendo Entertainment System",
        "gb" to "Nintendo - Game Boy",
        "gbc" to "Nintendo - Game Boy Color",
        "gba" to "Nintendo - Game Boy Advance",
        "nds" to "Nintendo - Nintendo DS",
        "n64" to "Nintendo - Nintendo 64",
        "gc" to "Nintendo - GameCube",
        "wii" to "Nintendo - Wii",
        "vb" to "Nintendo - Virtual Boy",
        "pokemini" to "Nintendo - Pokemon Mini",
        "md" to "Sega - Mega Drive - Genesis",
        "sms" to "Sega - Master System - Mark III",
        "gg" to "Sega - Game Gear",
        "segacd" to "Sega - Mega-CD - Sega CD",
        "saturn" to "Sega - Saturn",
        "dc" to "Sega - Dreamcast",
        "ps1" to "Sony - PlayStation",
        "psx" to "Sony - PlayStation",
        "ps2" to "Sony - PlayStation 2",
        "psp" to "Sony - PlayStation Portable",
        "pce" to "NEC - PC Engine - TurboGrafx 16",
        "pcfx" to "NEC - PC-FX",
        "a2600" to "Atari - 2600",
        "a7800" to "Atari - 7800",
        "lynx" to "Atari - Lynx",
        "jaguar" to "Atari - Jaguar",
        "ngp" to "SNK - Neo Geo Pocket",
        "ws" to "Bandai - WonderSwan",
        "coleco" to "Coleco - ColecoVision",
        "neocd" to "SNK - Neo Geo CD",
        "arcade" to "MAME",
        "dos" to "DOS",
    )

    /** O sistema do acervo pro jogo; a extensão separa os portáteis coloridos. */
    fun system(console: String, fileName: String): String? {
        val ext = fileName.substringAfterLast('.', "").lowercase()
        return when {
            ext == "gbc" -> SYSTEMS["gbc"]
            console == "ngp" && ext == "ngc" -> "SNK - Neo Geo Pocket Color"
            console == "ws" && ext == "wsc" -> "Bandai - WonderSwan Color"
            console == "pce" && ext in setOf("cue", "chd", "ccd") -> "NEC - PC Engine CD - TurboGrafx-CD"
            else -> SYSTEMS[console]
        }
    }

    /** O acervo troca & * / : ` < > ? \ | e aspas por _ nos nomes. */
    fun libretroName(name: String): String = name.replace(Regex("""[&*/:`<>?\\|"]"""), "_")

    /**
     * Nomes a tentar, do mais provável pro menos: o do arquivo; sem região no
     * nome, com as regiões mais comuns; e o título que o usuário deu.
     */
    fun candidates(fileName: String, title: String): List<String> {
        val base = fileName.substringBeforeLast('.').trim()
        val out = LinkedHashSet<String>()
        out += base
        if ('(' !in base) REGIONS.forEach { out += "$base ($it)" }
        if (title.isNotBlank() && title != base) {
            out += title
            if ('(' !in title) REGIONS.take(2).forEach { out += "$title ($it)" }
        }
        return out.map(::libretroName)
    }

    private val REGIONS = listOf("USA", "World", "Europe", "USA, Europe", "Japan")

    /** Endereços a tentar, em ordem; vazio se o console não tem pasta no acervo. */
    fun urls(console: String, fileName: String, title: String): List<String> {
        val system = system(console, fileName) ?: return emptyList()
        return candidates(fileName, title).map { BASE + encode(system) + "/Named_Boxarts/" + encode("$it.png") }
    }

    private fun encode(s: String) = URLEncoder.encode(s, "UTF-8").replace("+", "%20")

    /** A primeira capa que existir; null se nenhuma (ou sem internet). Bloqueia: chamar fora da interface. */
    fun fetch(console: String, fileName: String, title: String): ByteArray? {
        for (url in urls(console, fileName, title)) download(url)?.let { return it }
        return null
    }

    private fun download(url: String): ByteArray? = runCatching {
        val conn = URL(url).openConnection() as HttpURLConnection
        conn.connectTimeout = 8000
        conn.readTimeout = 15000
        conn.setRequestProperty("User-Agent", "AnyConsole")
        try {
            if (conn.responseCode != 200) return@runCatching null
            conn.inputStream.use { Importer.readUpTo(it, MAX_BYTES) }.takeIf { it.size < MAX_BYTES }
        } finally {
            conn.disconnect()
        }
    }.getOrNull()

    private const val MAX_BYTES = 8L * 1024 * 1024
}
