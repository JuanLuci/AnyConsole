package com.anyconsole.shell.library

import com.anyconsole.shell.CoreInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CoreMatchTest {

    private fun core(name: String, console: String, vararg exts: String) =
        CoreInfo("com.anyconsole.core.$name", "$name.Service", name, console, exts.toList(), "1")

    private val pcsx = core("pcsx", "ps1", "cue", "exe", "iso", "pbp")
    private val dosbox = core("dosbox", "dos", "zip", "exe", "com")
    private val ppsspp = core("ppsspp", "psp", "iso", "cso", "pbp")
    private val cores = listOf(pcsx, dosbox, ppsspp)

    /** Fake file: only the given chunks exist, padded with zeros. */
    private fun file(vararg parts: Pair<Long, ByteArray>): (Long, Int) -> ByteArray? = { offset, n ->
        parts.firstOrNull { it.first == offset }?.second?.copyOf(n)
    }

    private fun sniff(name: String, vararg parts: Pair<Long, ByteArray>) = CoreMatch.sniff(name, file(*parts))

    @Test
    fun exeGoesByHeader() {
        assertEquals("ps1", sniff("demo.exe", 0L to "PS-X EXE".toByteArray()))
        assertEquals("dos", sniff("JOGO.EXE", 0L to byteArrayOf('M'.code.toByte(), 'Z'.code.toByte(), 0x90.toByte())))
        assertNull(sniff("x.exe", 0L to byteArrayOf(1, 2, 3)))
        assertEquals(listOf(pcsx), CoreMatch.candidates("demo.exe", cores, "ps1"))
        assertEquals(listOf(dosbox), CoreMatch.candidates("JOGO.EXE", cores, "dos"))
    }

    @Test
    fun isoGoesByVolumeSystemId() {
        assertEquals("psp", sniff("jogo.iso", 0x8008L to "PSP GAME   ".toByteArray()))
        assertEquals("ps1", sniff("jogo.iso", 0x8008L to "PLAYSTATION".toByteArray()))
        assertNull(sniff("jogo.iso", 0x8008L to "WIN32      ".toByteArray()))
        assertEquals(listOf(ppsspp), CoreMatch.candidates("jogo.iso", cores, "psp"))
    }

    /** XDVDFS volume at [base]: the header in sector 32 and a root folder naming [exe]. */
    private fun xdvdfs(base: Int, exe: String): ByteArray {
        val d = ByteArray(base + 0x12000)
        "MICROSOFT*XBOX*MEDIA".toByteArray().copyInto(d, base + 0x10000)
        d.putLe(base + 0x10000 + 20, 0x22) // root folder in sector 0x22 (0x11000)
        d.putLe(base + 0x10000 + 24, 2048)
        exe.toByteArray().copyInto(d, base + 0x11000 + 14)
        return d
    }

    @Test
    fun xboxDiscsGoByTheirExecutable() {
        assertEquals("xbox", CoreMatch.sniff("halo.iso", mem(xdvdfs(0, "default.xbe"))))
        assertEquals("x360", CoreMatch.sniff("gow.iso", mem(xdvdfs(0, "default.xex"))))
        assertEquals("x360", CoreMatch.sniff("gow.iso", mem(xdvdfs(0x2080000, "other.bin"))))
        assertNull(CoreMatch.sniff("odd.iso", mem(xdvdfs(0, "readme.txt"))))
    }

    @Test
    fun ps3DiscHasItsSfbFile() {
        val d = psIso("")
        "PS3_DISC.SFB;1".toByteArray().copyInto(d, 20 * 2048 + 33)
        "WIN32      ".toByteArray().copyInto(d, 0x8008)
        assertEquals("ps3", CoreMatch.sniff("game.iso", mem(d)))
    }

    @Test
    fun pkgGoesByType() {
        fun pkg(type: Int) = byteArrayOf(0x7f, 'P'.code.toByte(), 'K'.code.toByte(), 'G'.code.toByte(), 0x80.toByte(), 0, 0, type.toByte())
        assertEquals("ps3", sniff("game.pkg", 0L to pkg(1)))
        assertEquals("vita", sniff("game.pkg", 0L to pkg(2)))
        assertNull(sniff("game.pkg", 0L to "PK\u0003\u0004abcd".toByteArray()))
    }

    @Test
    fun pbpGoesByPsar() {
        val head = ByteArray(0x28).also {
            "\u0000PBP".toByteArray().copyInto(it)
            it[0x25] = 0x10 // DATA.PSAR at 0x1000
        }
        assertEquals("ps1", sniff("EBOOT.PBP", 0L to head, 0x1000L to "PSISOIMG0000".toByteArray()))
        assertEquals("ps1", sniff("EBOOT.PBP", 0L to head, 0x1000L to "PSTITLEIMG".toByteArray()))
        assertEquals("psp", sniff("EBOOT.PBP", 0L to head, 0x1000L to ByteArray(4)))
        assertNull(sniff("EBOOT.PBP", 0L to "nada".toByteArray()))
    }

    /** Whole file in memory. */
    private fun mem(data: ByteArray): (Long, Int) -> ByteArray? = { offset, n ->
        if (offset + n <= data.size) data.copyOfRange(offset.toInt(), offset.toInt() + n) else null
    }

    private fun ByteArray.putLe(at: Int, v: Int) {
        for (k in 0 until 4) this[at + k] = (v ushr (8 * k)).toByte()
    }

    /** Minimal ISO 9660: "PLAYSTATION" and a SYSTEM.CNF at the root. */
    private fun psIso(cnf: String): ByteArray {
        val d = ByteArray(22 * 2048)
        "PLAYSTATION".toByteArray().copyInto(d, 0x8008)
        val root = 0x8000 + 156
        d.putLe(root + 2, 20)
        d.putLe(root + 10, 2048)
        val rec = 20 * 2048
        d[rec] = (33 + 12).toByte()
        d.putLe(rec + 2, 21)
        d.putLe(rec + 10, cnf.length)
        d[rec + 32] = 12
        "SYSTEM.CNF;1".toByteArray().copyInto(d, rec + 33)
        cnf.toByteArray().copyInto(d, 21 * 2048)
        return d
    }

    private fun zip(vararg names: String): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        for (n in names) {
            val h = ByteArray(30)
            "PK\u0003\u0004".toByteArray().copyInto(h)
            h.putLe(18, 3)
            h[26] = n.length.toByte()
            out.write(h)
            out.write(n.toByteArray())
            out.write("abc".toByteArray())
        }
        out.write("PK\u0001\u0002".toByteArray())
        out.write(ByteArray(26))
        return out.toByteArray()
    }

    @Test
    fun discElfAndZipGoByContent() {
        assertEquals("ps2", CoreMatch.sniff("jogo.iso", mem(psIso("BOOT2 = cdrom0:/SLUS_200.62;1"))))
        assertEquals("ps1", CoreMatch.sniff("jogo.iso", mem(psIso("BOOT = cdrom:/SCUS_944.26;1"))))
        val gc = ByteArray(0x9000).also { byteArrayOf(0xC2.toByte(), 0x33, 0x9F.toByte(), 0x3D).copyInto(it, 0x1C) }
        assertEquals("gc", CoreMatch.sniff("jogo.iso", mem(gc)))
        val wii = ByteArray(0x9000).also { byteArrayOf(0x5D, 0x1C, 0x9E.toByte(), 0xA3.toByte()).copyInto(it, 0x18) }
        assertEquals("wii", CoreMatch.sniff("jogo.iso", mem(wii)))

        // Dolphin's compressed formats: Mario Party 8 in RVZ is a Wii game, not GameCube.
        val wiiMagic = byteArrayOf(0x5D, 0x1C, 0x9E.toByte(), 0xA3.toByte())
        val gcMagic = byteArrayOf(0xC2.toByte(), 0x33, 0x9F.toByte(), 0x3D)
        val rvz = ByteArray(0x200).also { "RVZ\u0001".toByteArray().copyInto(it); wiiMagic.copyInto(it, 0x58 + 0x18) }
        assertEquals("wii", CoreMatch.sniff("Mario Party 8.rvz", mem(rvz)))
        val wia = ByteArray(0x200).also { "WIA\u0001".toByteArray().copyInto(it); gcMagic.copyInto(it, 0x58 + 0x1C) }
        assertEquals("gc", CoreMatch.sniff("jogo.wia", mem(wia)))
        val gcz = ByteArray(0x20).also { byteArrayOf(0x01, 0xC0.toByte(), 0x0B, 0xB1.toByte(), 1).copyInto(it) }
        assertEquals("wii", CoreMatch.sniff("jogo.gcz", mem(gcz)))
        gcz[4] = 0
        assertEquals("gc", CoreMatch.sniff("jogo.gcz", mem(gcz)))
        val ciso = ByteArray(0x9000).also { wiiMagic.copyInto(it, 0x8000 + 0x18) }
        assertEquals("wii", CoreMatch.sniff("jogo.ciso", mem(ciso)))
        assertNull(CoreMatch.sniff("jogo.rvz", mem(ByteArray(0x200))))

        val elf = ByteArray(0x28).also { "\u007fELF".toByteArray().copyInto(it) }
        elf[5] = 2
        elf[0x13] = 0x14
        assertEquals("gc", CoreMatch.sniff("x.elf", mem(elf)))
        elf[5] = 1
        elf[0x12] = 8
        elf[0x13] = 0
        assertEquals("psp", CoreMatch.sniff("x.elf", mem(elf)))
        elf[0x26] = 0x92.toByte() // e_flags of the EE (R5900)
        assertEquals("ps2", CoreMatch.sniff("x.elf", mem(elf)))

        assertEquals("dos", CoreMatch.sniff("keen.zip", mem(zip("KEEN/", "KEEN/KEEN4E.EXE"))))
        assertEquals("arcade", CoreMatch.sniff("gauntlet.zip", mem(zip("136034.101", "136034.102"))))
        assertNull(CoreMatch.sniff("x.zip", mem("nada de zip aqui, so texto pra completar trinta".toByteArray())))
    }

    @Test
    fun cueGoesByFirstTrack() {
        fun cue(text: String) = CoreMatch.sniff("Jogo (Disc 1).cue", mem(text.toByteArray()))
        assertEquals("ps1", cue("FILE \"Jogo (Track 1).bin\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n"))
        assertEquals("saturn", cue("FILE \"Jogo (Track 1).bin\" BINARY\r\n  TRACK 01 MODE1/2352\r\n  TRACK 02 AUDIO\r\n"))
        assertEquals("pce", cue("FILE \"a.bin\" BINARY\n  TRACK 01 AUDIO\nFILE \"b.bin\" BINARY\n  TRACK 02 MODE1/2352\n"))
        // Large sheet (several tracks before the first chunk ends) and lowercase.
        assertEquals("ps1", cue("rem " + "x".repeat(700) + "\nfile a.bin binary\n track 1 mode2/2352\n"))
        assertNull(cue("nada aqui"))
        assertEquals(listOf(pcsx), CoreMatch.candidates("Jogo.cue", cores, "ps1"))
    }

    @Test
    fun otherExtensionsAreNotSniffed() {
        assertNull(sniff("jogo.zip", 0L to "PS-X EXE".toByteArray()))
        assertEquals(listOf(pcsx, dosbox), CoreMatch.candidates("x.exe", cores, null))
    }

    // The test plugin as installed on phones: console "test", extensions "*".
    private val testPattern = core("testpattern", "test", "*")
    private val anyFile = core("anyfile", "other", "*")

    @Test
    fun testCoreDoesNotOpenUnknownFiles() {
        assertEquals(emptyList<CoreInfo>(), CoreMatch.candidates("jogo.xyz", listOf(testPattern)))
        assertEquals(emptyList<CoreInfo>(), CoreMatch.candidates("README", listOf(testPattern)))
        assertEquals(emptyList<CoreInfo>(), CoreMatch.candidates("jogo.xyz", cores + testPattern))
    }

    @Test
    fun otherGenericCoresStillOpenUnknownFiles() {
        assertEquals(listOf(anyFile), CoreMatch.candidates("jogo.xyz", listOf(testPattern, anyFile)))
        assertEquals(listOf(anyFile), CoreMatch.candidates("README", listOf(anyFile, testPattern)))
    }

    @Test
    fun testCoreOpensTestpatternFiles() {
        assertEquals(listOf(testPattern), CoreMatch.candidates("demo.testpattern", listOf(testPattern)))
        assertEquals(listOf(testPattern), CoreMatch.candidates("Demo.TESTPATTERN", cores + testPattern))
        assertEquals(listOf(testPattern, anyFile), CoreMatch.candidates("demo.testpattern", listOf(testPattern, anyFile)))
    }

    @Test
    fun oldGameOnTheTestCoreFindsNoCore() {
        // Added before the test core was limited: the stored core no longer opens it.
        assertNull(CoreMatch.resolve("jogo.gba", testPattern.id, listOf(testPattern)))
        assertEquals(anyFile, CoreMatch.resolve("jogo.gba", testPattern.id, listOf(testPattern, anyFile)))
        assertEquals(testPattern, CoreMatch.resolve("demo.testpattern", testPattern.id, listOf(anyFile, testPattern)))
    }

    @Test
    fun noCoreMessageSaysWhy() {
        // The stored test core is installed but doesn't open the file: "no core for .gba".
        assertEquals(CoreMatch.NoCore.EXTENSION, CoreMatch.noCore("jogo.gba", testPattern.id, listOf(testPattern)))
        assertEquals(CoreMatch.NoCore.FILE, CoreMatch.noCore("README", testPattern.id, listOf(testPattern)))
        // The stored core was uninstalled.
        assertEquals(CoreMatch.NoCore.CORE_GONE, CoreMatch.noCore("jogo.gba", testPattern.id, cores))
    }

    @Test
    fun coresScreenShowsTheTestCoresExtension() {
        assertEquals(listOf("testpattern"), CoreMatch.shownExtensions(testPattern))
        assertEquals(listOf("*"), CoreMatch.shownExtensions(anyFile))
        assertEquals(listOf("cue", "exe", "iso", "pbp"), CoreMatch.shownExtensions(pcsx))
    }

    /**
     * A Mega Drive cartridge: [system] at 0x100, [title] at 0x120 and 0x150,
     * [type] at 0x180 (the ROM header), [size] bytes in all.
     */
    private fun megaDrive(system: String, title: String = "SONIC THE HEDGEHOG", type: String = "GM", size: Int = 0x400): ByteArray {
        val d = ByteArray(size)
        system.toByteArray(Charsets.ISO_8859_1).copyInto(d, 0x100)
        title.toByteArray(Charsets.ISO_8859_1).copyInto(d, 0x120)
        title.toByteArray(Charsets.ISO_8859_1).copyInto(d, 0x150)
        type.toByteArray(Charsets.ISO_8859_1).copyInto(d, 0x180)
        return d
    }

    /** A Master System/Game Gear cartridge: "TMR SEGA" at [at], [region] in the last byte's high 4 bits. */
    private fun tmrSega(region: Int, at: Int = 0x7FF0, size: Int = 0x8000): ByteArray {
        val d = ByteArray(size)
        "TMR SEGA".toByteArray().copyInto(d, at)
        d[at + 15] = ((region shl 4) or 0x0C).toByte()
        return d
    }

    @Test
    fun megaDriveBinGoesByTheSystemName() {
        for (system in listOf("SEGA MEGA DRIVE ", "SEGA GENESIS    ", "SEGA_MEGA_DRIVE ", " SEGA MEGA DRIVE")) {
            assertEquals(system, "md", CoreMatch.sniff("Sonic.bin", mem(megaDrive(system))))
        }
        // Another Sega system in the same field: not a Mega Drive game.
        assertNull(CoreMatch.sniff("pico.bin", mem(megaDrive("SEGA PICO       "))))
    }

    @Test
    fun aBootRomIsNotAMegaDriveGame() {
        // The Mega CD BIOS: a Mega Drive header, the boot ROM's software type and title.
        assertNull(CoreMatch.sniff("bios_CD_U.bin", mem(megaDrive("SEGA GENESIS    ", "BOOT ROM VERSION 1.10", "BR"))))
        assertNull(CoreMatch.sniff("a.bin", mem(megaDrive("SEGA MEGA DRIVE ", "CD2 BIOS", "BR"))))
        assertNull(CoreMatch.sniff("b.bin", mem(megaDrive("SEGA MEGA DRIVE ", "CD2 Boot Rom", "  "))))
    }

    @Test
    fun a32xGameIsNotAMegaDriveGame() {
        assertNull(CoreMatch.sniff("knuckles.bin", mem(megaDrive("SEGA 32X        "))))
        val marked = megaDrive("SEGA GENESIS    ")
        "MARS CHECK MODE".toByteArray().copyInto(marked, 0x3C0)
        assertNull(CoreMatch.sniff("doom.bin", mem(marked)))
    }

    @Test
    fun masterSystemAndGameGearBinGoByTheRegionCode() {
        assertEquals("sms", CoreMatch.sniff("alex.bin", mem(tmrSega(4))))
        assertEquals("sms", CoreMatch.sniff("jp.bin", mem(tmrSega(3, at = 0x1FF0, size = 0x2000))))
        assertEquals("gg", CoreMatch.sniff("sonic.bin", mem(tmrSega(6))))
        assertEquals("gg", CoreMatch.sniff("sonic.bin", mem(tmrSega(7, at = 0x3FF0, size = 0x4000))))
        assertNull(CoreMatch.sniff("odd.bin", mem(tmrSega(0))))
    }

    @Test
    fun binWithoutAHeaderOrTooShortIsUnknown() {
        // An Atari 2600 dump: 4 KB with no header.
        assertNull(CoreMatch.sniff("pitfall.bin", mem(ByteArray(4096) { 0x4C })))
        assertNull(CoreMatch.sniff("zeros.bin", mem(ByteArray(0x8000))))
        assertNull(CoreMatch.sniff("short.bin", mem(megaDrive("SEGA MEGA DRIVE ").copyOf(0x180))))
        assertNull(CoreMatch.sniff("short.bin", mem(tmrSega(4).copyOf(0x7FF8))))
        assertNull(CoreMatch.sniff("empty.bin", mem(ByteArray(0))))
    }

    @Test
    fun aSniffedBinOnlyGoesToItsConsole() {
        val blastem = core("blastem", "md", "md", "gen", "bin")
        val gearsystem = core("gearsystem", "sms", "sms", "gg", "sg", "bin", "rom")
        val stella = core("stella", "a2600", "a26", "bin")
        val all = listOf(blastem, gearsystem, stella)
        assertEquals(listOf(blastem), CoreMatch.candidates("Sonic.bin", all, CoreMatch.sniff("Sonic.bin", mem(megaDrive("SEGA GENESIS    ")))))
        assertEquals(listOf(gearsystem), CoreMatch.candidates("alex.bin", all, CoreMatch.sniff("alex.bin", mem(tmrSega(4)))))
        assertEquals(all, CoreMatch.candidates("pitfall.bin", all, CoreMatch.sniff("pitfall.bin", mem(ByteArray(4096)))))
    }

    @Test
    fun aGameGearBinGoesToTheMasterSystemCoreWithoutAGameGearOne() {
        // Gearsystem as it is: one sms service that lists gg and bin.
        val gearsystem = core("gearsystem", "sms", "sms", "gg", "sg", "bin", "rom")
        val stella = core("stella", "a2600", "a26", "bin")
        val gg = CoreMatch.sniff("Shinobi.bin", mem(tmrSega(6)))
        assertEquals("gg", gg)
        assertEquals(listOf(gearsystem), CoreMatch.candidates("Shinobi.bin", listOf(gearsystem, stella), gg))
        // A Game Gear core that lists .bin wins.
        val gearsystemGg = core("gearsystemgg", "gg", "gg", "bin")
        assertEquals(listOf(gearsystemGg), CoreMatch.candidates("Shinobi.bin", listOf(gearsystem, gearsystemGg, stella), gg))
        // Nothing stands in for the Mega Drive: without a core of it, a Mega Drive .bin has none.
        val md = CoreMatch.sniff("Sonic.bin", mem(megaDrive("SEGA GENESIS    ")))
        assertEquals(emptyList<CoreInfo>(), CoreMatch.candidates("Sonic.bin", listOf(gearsystem, stella), md))
    }
}
