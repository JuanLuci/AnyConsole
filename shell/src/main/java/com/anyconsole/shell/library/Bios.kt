package com.anyconsole.shell.library

/**
 * Reconhece arquivos de BIOS no que o usuário adiciona, e diz pra que
 * console são e onde ficam na pasta `system` do core.
 *
 * As de PS1 e PS2 são reconhecidas pelo conteúdo (o nome varia de dump pra
 * dump: SCPH-70012.bin, ps2-0230a-20080220.bin...); as outras pelo nome que
 * os cores procuram, conferindo o tamanho quando ele é fixo.
 *
 * Não usa Android: dá pra testar no PC.
 */
object Bios {

    /** Uma BIOS reconhecida. */
    data class Match(
        /** Consoles dos cores que usam esta BIOS (ids do META_CONSOLE). */
        val consoles: Set<String>,
        /** Caminho dentro da pasta `system` do core, com o nome do arquivo. */
        val path: String,
        /** Pra mensagem: "PS2", "Saturn"... */
        val console: String,
    )

    private data class Named(val consoles: Set<String>, val dir: String, val console: String, val sizes: Set<Long> = emptySet())

    private const val KB = 1024L

    /** BIOS pelo nome exato que os cores procuram (minúsculas). */
    private val NAMED: Map<String, Named> = buildMap {
        val saturn = Named(setOf("saturn"), "", "Saturn", setOf(512 * KB))
        // saturn_bios.bin: o nome que o Yaba Sanshiro procura primeiro.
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
        // O mGBA (console "gba") também roda Game Boy.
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
        // NeoCD: uma das BIOS do console (front, top ou CDZ) e a tabela 000-lo.lo.
        listOf(
            "neocd_f.rom", "neocd_sf.rom", "front-sp1.bin", "neocd_t.rom", "neocd_st.rom", "top-sp1.bin",
            "neocd_z.rom", "neocd_sz.rom", "neocd.bin", "uni-bioscd.rom", "ng-lo.rom", "000-lo.lo",
        ).forEach { put(it, Named(setOf("neocd"), "neocd", "Neo Geo CD")) }
        // Romsets só de BIOS de placas de arcade: o MAME procura em
        // system/mame/bios (além da pasta do jogo), e o jogo não roda sem eles.
        listOf(
            "neogeo", "pgm", "naomi", "naomi2", "naomigd", "awbios", "hod2bios", "f355bios", "f355dlx",
            "cpzn1", "cpzn2", "tps", "coh1000a", "coh1000c", "coh1000t", "coh1000w", "coh1001l", "coh1002e",
            "coh1002m", "coh1002v", "coh3002c", "coh3002t", "stvbios", "skns", "decocass", "isgsm", "nss",
            "playch10", "megatech", "megaplay", "konamigx", "crysbios", "chihiro", "triforce", "segasp",
            "hikaru", "sys573", "sys246", "sys256", "hng64", "cdibios", "ar_bios", "alg_bios", "bubsys",
            "kf2k3pcb", "pgm2", "sammymdl", "mquake", "qsound_hle",
        ).forEach { put("$it.zip", Named(setOf("arcade"), "mame/bios", "Arcade")) }
    }

    /** Tamanho de uma BIOS de PS1. */
    const val PS1_SIZE = 512 * KB

    /** BIOS de PS2: 4 MB nas de console, até 8 MB juntando as ROMs extras. */
    val PS2_SIZES = (2048 * KB)..(8192 * KB)

    /** Quantos bytes do começo [identify] precisa ler pra decidir pelo conteúdo. */
    const val HEAD = 64 * 1024

    /**
     * Vale a pena ler o começo deste arquivo? Barato: só nome e tamanho.
     * [size] < 0 quando não se sabe.
     */
    fun isCandidate(name: String, size: Long): Boolean {
        val lower = name.lowercase()
        NAMED[lower]?.let { n -> return n.sizes.isEmpty() || size < 0 || size in n.sizes }
        if (size < 0) return false
        val ext = CoreMatch.extensionOf(lower)
        if (ext !in CONTENT_EXTENSIONS) return false
        return size == PS1_SIZE || size in PS2_SIZES
    }

    /** Um nome da lista de BIOS conhecidas (ex.: neogeo.zip), que se instala inteiro, mesmo sendo compactado. */
    fun isNamed(name: String): Boolean = name.lowercase() in NAMED

    /**
     * Nome de BIOS, sem olhar o tamanho: um da lista conhecida, ou um dump de
     * PlayStation ("SCPH-...") ou com "bios" no nome. Serve pra separar um
     * pacote de BIOS de um romset de arcade, cujos chips têm os mesmos
     * tamanhos (512 KB, 2-8 MB) que [isCandidate] aceita.
     */
    fun hasBiosName(name: String): Boolean {
        val lower = name.lowercase()
        return lower in NAMED || lower.startsWith("scph") || "bios" in lower
    }

    /** Extensões das BIOS de PS1/PS2 que aparecem nos dumps. */
    private val CONTENT_EXTENSIONS = setOf("bin", "rom", "rom0", "bios", "")

    /**
     * A BIOS deste arquivo, ou null se não é uma. [head]: os primeiros bytes
     * (pelo menos [HEAD], ou o arquivo inteiro se for menor).
     */
    fun identify(name: String, size: Long, head: ByteArray): Match? {
        val lower = name.lowercase()
        NAMED[lower]?.let { n ->
            if (n.sizes.isNotEmpty() && size !in n.sizes) return null
            return Match(n.consoles, join(n.dir, lower), n.console)
        }
        val ext = CoreMatch.extensionOf(lower)
        if (ext !in CONTENT_EXTENSIONS) return null
        if (size in PS2_SIZES && isPs2(head)) return Match(setOf("ps2"), join("pcsx2/bios", fileName(name, "bin")), "PS2")
        if (size == PS1_SIZE && isPs1(head)) return Match(setOf("ps1", "psx"), fileName(name, "bin"), "PS1")
        return null
    }

    /**
     * BIOS de PS2: o diretório da ROM ("romdir") começa com a entrada
     * "RESET" e logo depois "ROMDIR", em registros de 16 bytes.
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

    /** BIOS de PS1: o texto da Sony no cabeçalho, logo no começo da ROM. */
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

    /** Nome do arquivo sem pastas; sem extensão ganha [ext]. */
    private fun fileName(name: String, ext: String): String {
        val base = name.substringAfterLast('/').substringAfterLast('\\')
        return if ('.' in base) base else "$base.$ext"
    }
}
