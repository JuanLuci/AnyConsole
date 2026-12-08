package com.anyconsole.shell.library

/**
 * Recognizes BIOS files in what the user adds, and tells which console
 * they are for and where they go in the core's `system` folder.
 *
 * PS1 and PS2 ones are recognized by content (the name varies from dump to
 * dump: SCPH-70012.bin, ps2-0230a-20080220.bin...); the others by the name
 * the cores look for, checking the size when it is fixed.
 *
 * Doesn't use Android: can be tested on the PC.
 */
object Bios {

    /** A recognized BIOS. */
    data class Match(
        /** Consoles of the cores that use this BIOS (META_CONSOLE ids). */
        val consoles: Set<String>,
        /** Path inside the core's `system` folder, including the file name. */
        val path: String,
        /** For the message: "PS2", "Saturn"... */
        val console: String,
    )

    /** [file]: the name the core looks for, when it is not the lowercase one (case matters on Android). */
    private data class Named(
        val consoles: Set<String>,
        val dir: String,
        val console: String,
        val sizes: Set<Long> = emptySet(),
        val file: String? = null,
    )

    private const val KB = 1024L

    /** BIOS by the exact name the cores look for (lowercase). */
    private val NAMED: Map<String, Named> = buildMap {
        val saturn = Named(setOf("saturn"), "", "Saturn", setOf(512 * KB))
        // saturn_bios.bin: the name Yaba Sanshiro looks for first.
        listOf("sega_101.bin", "mpr-17933.bin", "saturn_bios.bin").forEach { put(it, saturn) }
        listOf("mpr-18811-mx.ic1", "mpr-19367-mx.ic1").forEach { put(it, saturn.copy(sizes = emptySet())) }
        put("bios7.bin", Named(setOf("nds"), "", "DS", setOf(16 * KB)))
        put("bios9.bin", Named(setOf("nds"), "", "DS", setOf(4 * KB)))
        put("firmware.bin", Named(setOf("nds"), "", "DS", setOf(128 * KB, 256 * KB, 512 * KB)))
        put("dc_boot.bin", Named(setOf("dc"), "dc", "Dreamcast", setOf(2048 * KB)))
        put("dc_flash.bin", Named(setOf("dc"), "dc", "Dreamcast", setOf(128 * KB)))
        listOf("syscard3.pce", "syscard2.pce", "syscard1.pce", "gexpress.pce").forEach {
            put(it, Named(setOf("pce"), "", "PC Engine CD"))
        }
        put("gba_bios.bin", Named(setOf("gba"), "", "GBA", setOf(16 * KB)))
        // mGBA (console "gba") also runs Game Boy.
        put("gb_bios.bin", Named(setOf("gb", "gba"), "", "Game Boy", setOf(256L)))
        put("gbc_bios.bin", Named(setOf("gb", "gba"), "", "Game Boy Color", setOf(2304L)))
        put("disksys.rom", Named(setOf("nes"), "", "Famicom Disk System", setOf(8 * KB)))
        put("bios.sms", Named(setOf("sms"), "", "Master System"))
        put("bios.gg", Named(setOf("sms"), "", "Game Gear"))
        put("lynxboot.img", Named(setOf("lynx"), "", "Atari Lynx", setOf(512L)))
        put("7800 bios (u).rom", Named(setOf("a7800"), "", "Atari 7800", setOf(4 * KB)))
        put("jagboot.rom", Named(setOf("jaguar"), "", "Atari Jaguar", setOf(128 * KB)))
        put("pcfx.rom", Named(setOf("pcfx"), "", "PC-FX", setOf(1024 * KB)))
        put("colecovision.rom", Named(setOf("coleco"), "", "ColecoVision", setOf(8 * KB)))
        put("bios.min", Named(setOf("pokemini"), "", "Pokémon mini", setOf(4 * KB)))
        // xemu: the MCPX boot ROM and the flash BIOS, dumped from the user's Xbox.
        put("mcpx_1.0.bin", Named(setOf("xbox"), "xemu", "Xbox", setOf(512L)))
        put("complex_4627v1.03.bin", Named(setOf("xbox"), "xemu", "Xbox", setOf(256 * KB, 1024 * KB), "Complex_4627v1.03.bin"))
        // RPCS3 installs the PS3 system software on the first game.
        put("ps3updat.pup", Named(setOf("ps3"), "", "PS3", file = "PS3UPDAT.PUP"))
        // Vita3K: the firmware and its preinst and font packages, under the names it looks for.
        put("psp2updat.pup", Named(setOf("vita"), "vita3k", "PS Vita", file = "firmware.pup"))
        listOf("firmware.pup", "preinst.pup", "font.pup").forEach { put(it, Named(setOf("vita"), "vita3k", "PS Vita")) }
        // NeoCD: one of the console's BIOS files (front, top or CDZ) and the 000-lo.lo table.
        listOf(
            "neocd_f.rom", "neocd_sf.rom", "front-sp1.bin", "neocd_t.rom", "neocd_st.rom", "top-sp1.bin",
            "neocd_z.rom", "neocd_sz.rom", "neocd.bin", "uni-bioscd.rom", "ng-lo.rom", "000-lo.lo",
        ).forEach { put(it, Named(setOf("neocd"), "neocd", "Neo Geo CD")) }
        // BIOS-only romsets of arcade boards: MAME looks in
        // system/mame/bios (besides the game's folder), and the game won't run without them.
        listOf(
            "neogeo", "pgm", "naomi", "naomi2", "naomigd", "awbios", "hod2bios", "f355bios", "f355dlx",
            "cpzn1", "cpzn2", "tps", "coh1000a", "coh1000c", "coh1000t", "coh1000w", "coh1001l", "coh1002e",
            "coh1002m", "coh1002v", "coh3002c", "coh3002t", "stvbios", "skns", "decocass", "isgsm", "nss",
            "playch10", "megatech", "megaplay", "konamigx", "crysbios", "chihiro", "triforce", "segasp",
            "hikaru", "sys573", "sys246", "sys256", "hng64", "cdibios", "ar_bios", "alg_bios", "bubsys",
            "kf2k3pcb", "pgm2", "sammymdl", "mquake", "qsound_hle",
        ).forEach { put("$it.zip", Named(setOf("arcade"), "mame/bios", "Arcade")) }
    }

    /** Size of a PS1 BIOS. */
    const val PS1_SIZE = 512 * KB

    /** PS2 BIOS: 4 MB for console ones, up to 8 MB including the extra ROMs. */
    val PS2_SIZES = (2048 * KB)..(8192 * KB)

    /** How many leading bytes [identify] needs to read to decide by content. */
    const val HEAD = 64 * 1024

    /**
     * Is it worth reading the start of this file? Cheap: name and size only.
     * [size] < 0 when unknown.
     */
    fun isCandidate(name: String, size: Long): Boolean {
        val lower = name.lowercase()
        NAMED[lower]?.let { n -> return n.sizes.isEmpty() || size < 0 || size in n.sizes }
        if (size < 0) return false
        val ext = CoreMatch.extensionOf(lower)
        if (ext !in CONTENT_EXTENSIONS) return false
        return size == PS1_SIZE || size in PS2_SIZES
    }

    /** A name from the known BIOS list (e.g. neogeo.zip), installed whole even though it's an archive. */
    fun isNamed(name: String): Boolean = name.lowercase() in NAMED

    /**
     * BIOS name, without looking at the size: one from the known list, or a
     * PlayStation dump ("SCPH-...") or one with "bios" in the name. Used to tell a
     * BIOS pack from an arcade romset, whose chips have the same
     * sizes (512 KB, 2-8 MB) that [isCandidate] accepts.
     */
    fun hasBiosName(name: String): Boolean {
        val lower = name.lowercase()
        return lower in NAMED || lower.startsWith("scph") || "bios" in lower
    }

    /** Extensions of PS1/PS2 BIOS files that show up in dumps. */
    private val CONTENT_EXTENSIONS = setOf("bin", "rom", "rom0", "bios", "")

    /**
     * The BIOS of this file, or null if it isn't one. [head]: the first bytes
     * (at least [HEAD], or the whole file if it's smaller).
     */
    fun identify(name: String, size: Long, head: ByteArray): Match? {
        val lower = name.lowercase()
        NAMED[lower]?.let { n ->
            if (n.sizes.isNotEmpty() && size !in n.sizes) return null
            return Match(n.consoles, join(n.dir, n.file ?: lower), n.console)
        }
        val ext = CoreMatch.extensionOf(lower)
        if (ext !in CONTENT_EXTENSIONS) return null
        if (size in PS2_SIZES && isPs2(head)) return Match(setOf("ps2"), join("pcsx2/bios", fileName(name, "bin")), "PS2")
        if (size == PS1_SIZE && isPs1(head)) return Match(setOf("ps1", "psx"), fileName(name, "bin"), "PS1")
        return null
    }

    /**
     * PS2 BIOS: the ROM directory ("romdir") starts with the "RESET" entry
     * followed right after by "ROMDIR", in 16-byte records.
     */
    fun isPs2(head: ByteArray): Boolean {
        val reset = "RESET".toByteArray()
        val romdir = "ROMDIR".toByteArray()
        var i = 0
        while (i + 32 <= head.size) {
            if (matches(head, i, reset) && (5 until 10).all { head[i + it] == 0.toByte() } && matches(head, i + 16, romdir)) return true
            i += 16
        }
        return false
    }

    /** PS1 BIOS: Sony's text in the header, right at the start of the ROM. */
    fun isPs1(head: ByteArray): Boolean {
        val sony = "Sony Computer Entertainment Inc".toByteArray()
        val end = minOf(head.size, 0x800) - sony.size
        return (0..end).any { matches(head, it, sony) }
    }

    private fun matches(data: ByteArray, at: Int, what: ByteArray): Boolean {
        if (at < 0 || at + what.size > data.size) return false
        for (k in what.indices) if (data[at + k] != what[k]) return false
        return true
    }

    private fun join(dir: String, name: String) = if (dir.isEmpty()) name else "$dir/$name"

    /** File name without folders; with no extension it gets [ext]. */
    private fun fileName(name: String, ext: String): String {
        val base = name.substringAfterLast('/').substringAfterLast('\\')
        return if ('.' in base) base else "$base.$ext"
    }
}
