package com.anyconsole.shell.library

import com.anyconsole.shell.CoreInfo

/** Which core opens which file, by the extension declared in META_EXTENSIONS. */
object CoreMatch {

    private const val ANY = "*"

    /**
     * The test plugin (`cores/testpattern`) declares "*" and opens anything
     * as a test pattern, so an unsupported file looked like a working game.
     * Installed copies keep declaring "*": the app limits it to this extension.
     */
    private const val TEST_CONSOLE = "test"
    private const val TEST_EXTENSION = "testpattern"

    fun extensionOf(fileName: String): String = fileName.substringAfterLast('.', "").lowercase()

    /** Extensions used by more than one console: only these go through [sniff]. */
    val AMBIGUOUS = setOf("exe", "iso", "pbp", "elf", "zip", "cue", "pkg", "rvz", "wia", "gcz", "ciso", "bin")

    /**
     * Version of what [sniff] recognizes. A quiet rescan remembers files whose
     * content named no console and doesn't read them again
     * ([FolderWatch.Checked]); when this changes, that memory is dropped, so
     * files seen by an older version are read again. Raise it whenever [sniff]
     * learns a format that a remembered file could have.
     * 1: Mega Drive, Master System and Game Gear in .bin files.
     */
    const val SNIFF_VERSION = 1

    /**
     * Dolphin's compressed formats, GameCube or Wii by content. They were
     * taken as GameCube before (a Wii .rvz opened as a GameCube game), so
     * games already in the library get checked again.
     */
    val RECHECK = setOf("rvz", "wia", "gcz", "ciso")

    private fun ByteArray.text(n: Int) = if (size >= n) String(this, 0, n, Charsets.ISO_8859_1) else ""
    private fun ByteArray.u16le(i: Int) = (this[i].toInt() and 0xff) or ((this[i + 1].toInt() and 0xff) shl 8)
    private fun ByteArray.u32le(i: Int) = (u16le(i).toLong()) or (u16le(i + 2).toLong() shl 16)

    /**
     * Console of a file whose extension serves more than one console, by
     * content; [read] reads `n` bytes starting at `offset` (null if it can't).
     * The same as Windows' `catalog::sniff_with`:
     * - `.exe`: "PS-X EXE" is PlayStation, "MZ" is DOS;
     * - `.iso`: GameCube/Wii magic number in the header; otherwise the
     *   ISO 9660 volume's system identifier (byte 0x8008), "PSP GAME"
     *   on PSP and "PLAYSTATION" on PS1 and PS2 (the PS2 one has "BOOT2" in
     *   SYSTEM.CNF); "PlayStation3" in sector 1 or PS3_DISC.SFB at the root
     *   is PS3; an XDVDFS volume
     *   (Xbox's file system) is Xbox with default.xbe and Xbox 360 with
     *   default.xex;
     * - `.pkg`: the header's type, 1 on PS3 and 2 on PSP/Vita;
     * - `.pbp` (EBOOT): the `DATA.PSAR` of a converted PS1 game starts with
     *   "PSISOIMG" or "PSTITLEIMG"; without that it's PSP;
     * - `.elf`: PowerPC is GameCube; MIPS is PS2 if e_flags says R5900 (the
     *   EE), otherwise PSP;
     * - `.zip`: with .exe/.com/.bat it's DOS; chips only is an arcade romset;
     * - `.bin`: a Mega Drive or Master System/Game Gear cartridge by its header
     *   (see [segaCartridge]).
     *
     * Android only:
     * - `.cue`: the type of the first track. A PS1 disc is all MODE2 (XA), a
     *   Saturn one starts with the MODE1 data track and a PC Engine CD one with
     *   an audio track (the "use a CD-ROM²" warning). Windows reads the
     *   data track (`catalog::cue_console`); here the sheet arrives by URI,
     *   without access to the track.
     *
     * Other extensions, or unknown content, give null.
     */
    fun sniff(fileName: String, read: (offset: Long, n: Int) -> ByteArray?): String? {
        return when (extensionOf(fileName)) {
            "cue" -> {
                val track = CUE_TRACK.find(readText(read, MAX_CUE))?.groupValues?.get(1)?.uppercase() ?: return null
                when {
                    track.startsWith("MODE2") -> "ps1"
                    track.startsWith("MODE1") -> "saturn"
                    track == "AUDIO" -> "pce"
                    else -> null
                }
            }
            "elf" -> {
                val h = read(0, 0x28) ?: return null
                if (h.text(4) != "\u007fELF") return null
                val machine = if (h[5].toInt() == 2) {
                    ((h[0x12].toInt() and 0xff) shl 8) or (h[0x13].toInt() and 0xff)
                } else {
                    h.u16le(0x12)
                }
                when (machine) {
                    0x14 -> "gc"
                    // e_flags: machine 0x92 is the PS2's R5900; the PSP's Allegrex is 0xA2.
                    8 -> if (h[5].toInt() != 2 && (h[0x26].toInt() and 0xff) == 0x92) "ps2" else "psp"
                    else -> null
                }
            }
            "zip" -> zipConsole(read)
            "bin" -> segaCartridge(read)
            "exe" -> {
                val h = read(0, 8) ?: return null
                when {
                    h.text(8) == "PS-X EXE" -> "ps1"
                    h.text(2) == "MZ" -> "dos"
                    else -> null
                }
            }
            // WIA and RVZ keep a copy of the disc header at 0x58.
            "rvz", "wia" -> nintendoDisc(read, 0x58)
            // GCZ: the header says it (sub type 0 GameCube, 1 Wii).
            "gcz" -> {
                val h = read(0, 8) ?: return null
                if (h.u32le(0) != 0xB10BC001L) return null
                when (h.u32le(4)) {
                    0L -> "gc"
                    1L -> "wii"
                    else -> null
                }
            }
            // CISO: a 0x8000-byte block map, then the disc from its first block.
            "ciso" -> nintendoDisc(read, 0x8000)
            "iso" -> {
                segaDisc(read)?.let { return it }
                // A GameCube/Wii disc isn't ISO 9660: magic number in the header.
                nintendoDisc(read, 0)?.let { return it }
                xbox(read)?.let { return it }
                if (read(0x800, 12)?.text(12) == "PlayStation3") return "ps3"
                val id = read(0x8008, 11) ?: return null
                when {
                    id.text(8) == "PSP GAME" -> "psp"
                    id.text(11) == "PLAYSTATION" -> playstation(read)
                    isoFile(read, "PS3_DISC.SFB") != null -> "ps3"
                    else -> null
                }
            }
            "pkg" -> {
                val h = read(0, 8) ?: return null
                if (h.text(4) != "\u007fPKG") return null
                when (((h[6].toInt() and 0xff) shl 8) or (h[7].toInt() and 0xff)) {
                    1 -> "ps3"
                    2 -> "vita"
                    else -> null
                }
            }
            "pbp" -> {
                val h = read(0, 0x28) ?: return null
                if (h.text(4) != "\u0000PBP") return null
                val psar = (h[0x24].toLong() and 0xff) or ((h[0x25].toLong() and 0xff) shl 8) or
                    ((h[0x26].toLong() and 0xff) shl 16) or ((h[0x27].toLong() and 0xff) shl 24)
                val d = read(psar, 10)
                if (d != null && (d.text(8) == "PSISOIMG" || d.text(10) == "PSTITLEIMG")) "ps1" else "psp"
            }
            else -> null
        }
    }

    /**
     * Xbox or Xbox 360 disc: the XDVDFS volume ("MICROSOFT*XBOX*MEDIA" in its
     * sector 32) at the start of an XISO, or after the video partition of a
     * full dump (XGD1 at 0x18300000, XGD2 at 0xFD90000, XGD3 at 0x2080000).
     * The game's executable in the root folder tells them apart.
     */
    private fun xbox(read: (Long, Int) -> ByteArray?): String? {
        for (base in XDVDFS_OFFSETS) {
            val h = read(base + 0x10000, 28) ?: continue
            if (h.text(20) != XDVDFS_MAGIC) continue
            val dir = read(base + h.u32le(20) * 2048, minOf(h.u32le(24), 16L * 1024).toInt())
            val names = dir?.let { String(it, Charsets.ISO_8859_1).lowercase() }.orEmpty()
            return when {
                "default.xex" in names -> "x360"
                "default.xbe" in names -> "xbox"
                base == 0x18300000L -> "xbox"
                base != 0L -> "x360"
                else -> null
            }
        }
        return null
    }

    private const val XDVDFS_MAGIC = "MICROSOFT*XBOX*MEDIA"
    private val XDVDFS_OFFSETS = longArrayOf(0L, 0x18300000L, 0xFD90000L, 0x2080000L)

    /** PS1 or PS2 on a volume already known to be PlayStation: the PS2 one has "BOOT2" in SYSTEM.CNF. */
    private fun playstation(read: (Long, Int) -> ByteArray?): String {
        val cnf = isoFile(read, "SYSTEM.CNF")
        return if (cnf != null && "BOOT2" in String(cnf, Charsets.ISO_8859_1)) "ps2" else "ps1"
    }

    /** GameCube or Wii by the magic number of a disc header at [at] (Wii at 0x18, GameCube at 0x1C). */
    private fun nintendoDisc(read: (Long, Int) -> ByteArray?, at: Long): String? {
        val h = read(at + 0x18, 8) ?: return null
        return when {
            h.u32le(4) == 0x3D9F33C2L -> "gc"
            h.u32le(0) == 0xA39E1C5DL -> "wii"
            else -> null
        }
    }

    /**
     * A Sega cartridge dumped as `.bin`. Other consoles' `.bin` files (an
     * Atari 2600 dump, a disc track) have no header to go by: null.
     *
     * Mega Drive: the ROM header at 0x100 starts with the system name, as Sega
     * Retro's "ROM header" page describes. Besides "SEGA MEGA DRIVE" and
     * "SEGA GENESIS", "SEGA_MEGA_DRIVE" and " SEGA MEGA DRIVE" (one byte late)
     * show up in released games: both are in GNOME Games' list of system names
     * and in file(1)'s magic ("SEGA" at 0x101). Only the first 15 characters
     * count, as GNOME Games does: the 16th is sometimes junk. Not a Mega Drive
     * game, though it starts with "SEGA":
     * - a 32X game: "SEGA 32X" there, or the 32X's "MARS CHECK MODE" at 0x3C0
     *   (file(1)'s magic); PicoDrive opens those, not a Mega Drive core;
     * - a boot ROM, such as the Mega CD BIOS, which has a Mega Drive header too:
     *   "BR" as the software type at 0x180 (file(1)'s magic: "Sega Mega CD Boot
     *   ROM image"), or "BOOT ROM" in one of the titles (0x120 and 0x150).
     *   [Bios] has no rule for these, so this is what keeps them out of folders.
     *
     * Master System and Game Gear: "TMR SEGA" at 0x7FF0, 0x3FF0 or 0x1FF0, where
     * the console's BIOS looks for it, and the region code in the high 4 bits of
     * the header's last byte: 3 and 4 are Master System, 5 to 7 Game Gear (SMS
     * Power's "ROM header" page).
     */
    private fun segaCartridge(read: (Long, Int) -> ByteArray?): String? {
        val h = read(0x100, 0x100)
        if (h != null && (h.text(4) == "SEGA" || h.text(5) == " SEGA")) {
            val system = h.text(15)
            if (MEGA_DRIVE_NAMES.none { system.startsWith(it) }) return null
            if (read(0x3C0, 15)?.text(15) == "MARS CHECK MODE") return null
            val titles = String(h, 0x20, 0x60, Charsets.ISO_8859_1).uppercase()
            if (String(h, 0x80, 2, Charsets.ISO_8859_1) == "BR" || "BOOT ROM" in titles) return null
            return "md"
        }
        for (at in TMR_SEGA_OFFSETS) {
            val t = read(at, 16) ?: continue
            if (t.text(8) != "TMR SEGA") continue
            return when ((t[15].toInt() and 0xf0) shr 4) {
                3, 4 -> "sms"
                5, 6, 7 -> "gg"
                else -> null
            }
        }
        return null
    }

    private val MEGA_DRIVE_NAMES = listOf("SEGA MEGA DRIVE", "SEGA GENESIS", "SEGA_MEGA_DRIVE", " SEGA MEGA DRIV")
    private val TMR_SEGA_OFFSETS = longArrayOf(0x7FF0, 0x3FF0, 0x1FF0)

    /** Mega CD and Saturn: sector 0 of the disc starts with the system name. */
    private fun segaDisc(read: (Long, Int) -> ByteArray?): String? {
        val h = read(0, 16) ?: return null
        return when {
            h.text(14) == "SEGADISCSYSTEM" -> "segacd"
            h.text(15) == "SEGA SEGASATURN" -> "saturn"
            else -> null
        }
    }

    /**
     * Console of a disc by the content of the first data track of a
     * `.cue`. [sheet] is the sheet's text; [openTrack] opens a file listed
     * in it, by name (null if missing). [read] in [discConsole] sees the
     * track's 2048-byte sectors, without the raw sectors' header:
     * - sector 0 with "SEGADISCSYSTEM" is Mega CD; with "SEGA SEGASATURN", Saturn;
     * - sector 0 with "PC-FX:Hu_CD-ROM" is PC-FX;
     * - sector 1 with "PC Engine CD-ROM SYSTEM" at 0x20 is PC Engine CD;
     * - ISO 9660 volume "PLAYSTATION" is PS1 or PS2;
     * - volume with IPL.TXT at the root is Neo Geo CD.
     * Null if the sheet has no data track or it couldn't be read.
     */
    fun sniffCueData(sheet: String, openTrack: (String) -> ((Long, Int) -> ByteArray?)?): String? {
        val track = cueDataTrack(sheet) ?: return null
        val raw = openTrack(track.file) ?: return null
        return discConsole(cooked(raw, track.mode, track.start))
    }

    private fun discConsole(read: (Long, Int) -> ByteArray?): String? {
        segaDisc(read)?.let { return it }
        val s0 = read(0, 32) ?: return null
        if (s0.text(15) == "PC-FX:Hu_CD-ROM") return "pcfx"
        if (read(2048 + 0x20, 23)?.text(23) == "PC Engine CD-ROM SYSTEM") return "pce"
        if (read(0x8008, 11)?.text(11) == "PLAYSTATION") return playstation(read)
        if (isoFile(read, "IPL.TXT") != null) return "neocd"
        return null
    }

    /** A sheet's data track: file, mode (e.g. "MODE1/2352") and where it starts in the file, in sectors. */
    private data class CueTrack(val file: String, val mode: String, val start: Long)

    private fun cueDataTrack(sheet: String): CueTrack? {
        var file: String? = null
        var mode: String? = null
        for (line in sheet.lineSequence()) {
            val t = line.trim()
            val word = t.substringBefore(' ').uppercase()
            val rest = t.substringAfter(' ', "").trim()
            when (word) {
                "FILE" -> {
                    file = if (rest.startsWith('"')) rest.drop(1).substringBefore('"') else rest.substringBeforeLast(' ')
                    mode = null
                }
                "TRACK" -> mode = rest.split(WHITESPACE).getOrNull(1)?.uppercase()?.takeIf { it.startsWith("MODE") }
                "INDEX" -> {
                    val parts = rest.split(WHITESPACE)
                    val f = file
                    val m = mode
                    if (f != null && m != null && parts.getOrNull(0)?.toIntOrNull() == 1) {
                        val msf = parts.getOrNull(1)?.split(':')?.mapNotNull { it.toLongOrNull() }
                        if (msf == null || msf.size != 3) return null
                        return CueTrack(f, m, (msf[0] * 60 + msf[1]) * 75 + msf[2])
                    }
                }
            }
        }
        return null
    }

    private val WHITESPACE = Regex("""\s+""")

    /**
     * A track's 2048-bytes-per-sector data, starting at the file's sector
     * [start]. A 2352-byte raw sector has a 16-byte header in MODE1
     * and 24 in MODE2 (XA); 2336 is MODE2 without the sync.
     */
    private fun cooked(raw: (Long, Int) -> ByteArray?, mode: String, start: Long): (Long, Int) -> ByteArray? {
        val size = mode.substringAfter('/', "2048").toIntOrNull() ?: 2048
        val header = when {
            size == 2048 -> 0
            size == 2336 -> 8
            mode.startsWith("MODE1") -> 16
            else -> 24
        }
        return { offset, n ->
            val out = ByteArray(n)
            var done = 0
            var ok = true
            while (ok && done < n) {
                val pos = offset + done
                val within = (pos % 2048).toInt()
                val take = minOf(2048 - within, n - done)
                val chunk = raw((start + pos / 2048) * size + header + within, take)
                if (chunk == null || chunk.size < take) ok = false else System.arraycopy(chunk, 0, out, done, take)
                done += take
            }
            if (ok) out else null
        }
    }

    private const val MAX_CUE = 16 * 1024
    private val CUE_TRACK = Regex("""(?im)^\s*TRACK\s+\d+\s+(\S+)""")

    /**
     * Start of a text file, up to [max] bytes. [read] only returns
     * whole chunks, so at the end of the file the chunks get smaller.
     */
    private fun readText(read: (Long, Int) -> ByteArray?, max: Int): String {
        val out = StringBuilder()
        var off = 0L
        var step = 512
        while (step > 0 && off < max) {
            val chunk = read(off, step)
            if (chunk == null) {
                step /= 2
                continue
            }
            out.append(String(chunk, Charsets.ISO_8859_1))
            off += chunk.size
        }
        return out.toString()
    }

    /** File at the root of an ISO 9660 volume (up to 4 KB), by name without the version (";1"). */
    private fun isoFile(read: (Long, Int) -> ByteArray?, name: String): ByteArray? {
        val sector = 2048L
        val root = read(16 * sector + 156, 34) ?: return null
        val lba = root.u32le(2)
        val len = minOf(root.u32le(10), 8 * sector).toInt()
        val dir = read(lba * sector, len) ?: return null
        var i = 0
        while (i + 33 < dir.size) {
            val rec = dir[i].toInt() and 0xff
            if (rec == 0) {
                // Records don't cross sectors: skip to the next one.
                i = (i / sector.toInt() + 1) * sector.toInt()
                continue
            }
            val n = dir[i + 32].toInt() and 0xff
            if (i + 33 + n > dir.size) return null
            val id = String(dir, i + 33, n, Charsets.ISO_8859_1).substringBefore(';')
            if (id.equals(name, ignoreCase = true)) {
                val size = minOf(dir.u32le(i + 10), 4096L).toInt()
                return read(dir.u32le(i + 2) * sector, size)
            }
            i += rec
        }
        return null
    }

    /**
     * DOS zip (has .exe/.com/.bat) or arcade romset (chips only). Walks
     * the local headers; with sizes in the data descriptor (bit 3), gives up.
     */
    private fun zipConsole(read: (Long, Int) -> ByteArray?): String? {
        var off = 0L
        repeat(256) {
            val h = read(off, 30) ?: return null
            if (h.text(4) != "PK\u0003\u0004") {
                // End of the files (central directory): no DOS executable.
                return if (off > 0 && h.text(4) == "PK\u0001\u0002") "arcade" else null
            }
            val flags = h.u16le(6)
            val size = h.u32le(18)
            val nameLen = h.u16le(26)
            val extra = h.u16le(28)
            val name = read(off + 30, nameLen)?.let { String(it, Charsets.ISO_8859_1).lowercase() } ?: return null
            if (name.endsWith(".exe") || name.endsWith(".com") || name.endsWith(".bat")) return "dos"
            if (flags and 8 != 0) return null
            off += 30 + nameLen + extra + size
        }
        return null
    }

    /**
     * Cores that open the file. Those that declare the extension come first and,
     * if there are any, the generic ones ("*") are left out. With [console] (the
     * result of [sniff]), only that console's cores, or those of the console
     * that stands in for it ([STAND_IN]) when it has none. The generic test core
     * only opens [TEST_EXTENSION] files.
     */
    fun candidates(fileName: String, cores: List<CoreInfo>, console: String? = null): List<CoreInfo> {
        val ext = extensionOf(fileName)
        fun of(c: String?) = cores.filter { ext in it.extensions && (c == null || it.console == c) }
        val exact = when {
            ext.isEmpty() -> emptyList()
            else -> of(console).ifEmpty { STAND_IN[console]?.let(::of).orEmpty() }
        }
        return exact.ifEmpty {
            cores.filter { ANY in it.extensions && (it.console != TEST_CONSOLE || ext == TEST_EXTENSION) }
        }
    }

    /**
     * Core to open [game] now. Keeps the stored core while it's still
     * a good choice. If it was uninstalled, or it was a generic one and now
     * there is a specific core for the extension, switches to the best candidate.
     */
    fun resolve(game: Game, cores: List<CoreInfo>): CoreInfo? = resolve(game.fileName, game.coreId, cores)

    /**
     * [resolve] without [Game] (its Uri is Android-only). Null if no core opens
     * the file now, e.g. a game added to the test core before it was limited
     * to [TEST_EXTENSION]: the caller shows the "no core" message.
     */
    fun resolve(fileName: String, coreId: String, cores: List<CoreInfo>): CoreInfo? {
        val candidates = candidates(fileName, cores)
        return candidates.firstOrNull { it.id == coreId } ?: candidates.firstOrNull()
    }

    /**
     * A console whose games a core of another one runs. Gearsystem is a single
     * `sms` service that lists `gg` and `bin`, and turns Game Gear on from the
     * header's region code, so a Game Gear `.bin` goes to it unless a `gg`
     * core lists the extension.
     */
    private val STAND_IN = mapOf("gg" to "sms")

    /** Why [resolve] found no core for a game, to pick the message. */
    enum class NoCore {
        /** The stored core isn't installed anymore. */
        CORE_GONE,
        /** No installed core opens the file's extension. */
        EXTENSION,
        /** The file has no extension, and no installed core opens it. */
        FILE,
    }

    /** Which "no core" message to show when [resolve] gives null for [fileName] stored on [coreId]. */
    fun noCore(fileName: String, coreId: String, cores: List<CoreInfo>): NoCore = when {
        cores.none { it.id == coreId } -> NoCore.CORE_GONE
        extensionOf(fileName).isEmpty() -> NoCore.FILE
        else -> NoCore.EXTENSION
    }

    /**
     * Extensions to show for [core] on the Cores screen. The test core declares
     * "*", but [candidates] only gives it [TEST_EXTENSION] files.
     */
    fun shownExtensions(core: CoreInfo): List<String> =
        if (core.console == TEST_CONSOLE && ANY in core.extensions) {
            (core.extensions - ANY + TEST_EXTENSION).distinct()
        } else {
            core.extensions
        }
}
