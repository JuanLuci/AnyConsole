package com.anyconsole.shell.library

import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * Automatic covers from the libretro collection (thumbnails.libretro.com): a
 * game's cover lives at `<system>/Named_Boxarts/<No-Intro name>.png`, and the ROM's
 * file name is usually that name ("Super Mario World (USA).sfc").
 *
 * Only [download] needs the network; the rest can be tested on the PC.
 */
object Covers {

    private const val BASE = "https://thumbnails.libretro.com/"

    /** The system's folder in the collection, per console of ours. */
    private val SYSTEMS = mapOf(
        "nes" to "Nintendo - Nintendo Entertainment System",
        "snes" to "Nintendo - Super Nintendo Entertainment System",
        "gb" to "Nintendo - Game Boy",
        "gbc" to "Nintendo - Game Boy Color",
        "gba" to "Nintendo - Game Boy Advance",
        "nds" to "Nintendo - Nintendo DS",
        "3ds" to "Nintendo - Nintendo 3DS",
        "n64" to "Nintendo - Nintendo 64",
        "gc" to "Nintendo - GameCube",
        "wii" to "Nintendo - Wii",
        "wiiu" to "Nintendo - Wii U",
        "ps3" to "Sony - PlayStation 3",
        "vita" to "Sony - PlayStation Vita",
        "xbox" to "Microsoft - Xbox",
        "x360" to "Microsoft - Xbox 360",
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

    /** The collection's system for the game; the extension tells the color handhelds apart. */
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

    /** The collection replaces & * / : ` < > ? \ | and quotes with _ in names. */
    fun libretroName(name: String): String = name.replace(Regex("""[&*/:`<>?\\|"]"""), "_")

    /**
     * Names to try, from most to least likely: the file's; with no region in the
     * name, with the most common regions; and the title the user gave.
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

    /** URLs to try, in order; empty if the console has no folder in the collection. */
    fun urls(console: String, fileName: String, title: String): List<String> {
        val system = system(console, fileName) ?: return emptyList()
        return candidates(fileName, title).map { BASE + encode(system) + "/Named_Boxarts/" + encode("$it.png") }
    }

    private fun encode(s: String) = URLEncoder.encode(s, "UTF-8").replace("+", "%20")

    /** The first cover that exists; null if none (or no internet). Blocking: call off the UI thread. */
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
