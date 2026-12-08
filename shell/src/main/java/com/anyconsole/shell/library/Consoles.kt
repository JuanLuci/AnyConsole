package com.anyconsole.shell.library

/** Display name of a console, from the id the core declares in META_CONSOLE. */
data class ConsoleInfo(val id: String, val shortName: String, val fullName: String)

object Consoles {

    private val known = listOf(
        ConsoleInfo("nes", "NES", "NES"),
        ConsoleInfo("snes", "SNES", "Super NES"),
        ConsoleInfo("gb", "GB", "Game Boy"),
        ConsoleInfo("gbc", "GBC", "Game Boy Color"),
        ConsoleInfo("gba", "GBA", "Game Boy Advance"),
        ConsoleInfo("nds", "NDS", "Nintendo DS"),
        ConsoleInfo("3ds", "3DS", "Nintendo 3DS"),
        ConsoleInfo("n64", "N64", "Nintendo 64"),
        ConsoleInfo("gc", "GC", "GameCube"),
        ConsoleInfo("wii", "Wii", "Wii"),
        ConsoleInfo("wiiu", "Wii U", "Wii U"),
        ConsoleInfo("switch", "NS", "Nintendo Switch"),
        ConsoleInfo("md", "MD", "Mega Drive"),
        ConsoleInfo("sms", "SMS", "Master System"),
        ConsoleInfo("gg", "GG", "Game Gear"),
        ConsoleInfo("saturn", "SAT", "Saturn"),
        ConsoleInfo("dc", "DC", "Dreamcast"),
        ConsoleInfo("ps1", "PS1", "PlayStation"),
        ConsoleInfo("psx", "PS1", "PlayStation"),
        ConsoleInfo("ps2", "PS2", "PlayStation 2"),
        ConsoleInfo("ps3", "PS3", "PlayStation 3"),
        ConsoleInfo("ps4", "PS4", "PlayStation 4"),
        ConsoleInfo("psp", "PSP", "PSP"),
        ConsoleInfo("vita", "Vita", "PS Vita"),
        ConsoleInfo("xbox", "Xbox", "Xbox"),
        ConsoleInfo("x360", "360", "Xbox 360"),
        ConsoleInfo("arcade", "ARC", "Arcade"),
        ConsoleInfo("a2600", "2600", "Atari 2600"),
        ConsoleInfo("pce", "PCE", "PC Engine"),
        ConsoleInfo("pcfx", "PC-FX", "PC-FX"),
        ConsoleInfo("segacd", "MCD", "Mega CD"),
        ConsoleInfo("neocd", "NGCD", "Neo Geo CD"),
        ConsoleInfo("ngp", "NGP", "Neo Geo Pocket"),
        ConsoleInfo("ws", "WS", "WonderSwan"),
        ConsoleInfo("vb", "VB", "Virtual Boy"),
        ConsoleInfo("lynx", "Lynx", "Atari Lynx"),
        ConsoleInfo("a7800", "7800", "Atari 7800"),
        ConsoleInfo("jaguar", "JAG", "Atari Jaguar"),
        ConsoleInfo("coleco", "CV", "ColecoVision"),
        ConsoleInfo("pokemini", "PM", "Pokémon mini"),
        ConsoleInfo("dos", "DOS", "DOS"),
        ConsoleInfo("test", "TEST", "Test pattern"),
    ).associateBy { it.id }

    fun get(id: String): ConsoleInfo =
        known[id.lowercase()] ?: ConsoleInfo(id, id.uppercase().take(5), id.uppercase())
}
