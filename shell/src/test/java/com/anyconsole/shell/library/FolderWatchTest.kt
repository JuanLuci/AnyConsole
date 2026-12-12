package com.anyconsole.shell.library

import org.junit.Assert.assertEquals
import org.junit.Test

class FolderWatchTest {

    private val gba = "content://com.android.externalstorage.documents/tree/primary%3AGames%2FGBA"
    private val games = "content://com.android.externalstorage.documents/tree/primary%3AGames"

    private fun inTree(tree: String, doc: String) = "$tree/document/$doc"

    @Test
    fun addingTheSameFolderTwiceKeepsOneEntry() {
        val once = FolderWatch.added(emptyList(), WatchedFolder(gba, "GBA"))
        val twice = FolderWatch.added(once, WatchedFolder(gba, "GBA"))
        assertEquals(listOf(WatchedFolder(gba, "GBA")), twice)
    }

    @Test
    fun addingAMissingFolderAgainClearsTheMark() {
        val list = listOf(WatchedFolder(games, "Games"), WatchedFolder(gba, "GBA", missing = true))
        assertEquals(
            listOf(WatchedFolder(games, "Games"), WatchedFolder(gba, "GBA (2)")),
            FolderWatch.added(list, WatchedFolder(gba, "GBA (2)")),
        )
    }

    @Test
    fun theSameDocumentThroughAnotherFolderHasTheSameKey() {
        val viaGba = inTree(gba, "primary%3AGames%2FGBA%2Fa.gba")
        val viaGames = inTree(games, "primary%3AGames%2FGBA%2Fa.gba")
        val picked = "content://com.android.externalstorage.documents/document/primary%3AGames%2FGBA%2Fa.gba"
        assertEquals(FolderWatch.documentKey(picked), FolderWatch.documentKey(viaGba))
        assertEquals(FolderWatch.documentKey(picked), FolderWatch.documentKey(viaGames))
        // Same id on another provider is another file.
        assertEquals(
            false,
            FolderWatch.documentKey("content://other.provider/document/primary%3AGames%2FGBA%2Fa.gba") == FolderWatch.documentKey(picked),
        )
        // Not a document: left alone.
        assertEquals("file:///sdcard/a.gba", FolderWatch.documentKey("file:///sdcard/a.gba"))
    }

    @Test
    fun onlyGamesNotInTheLibraryAreNew() {
        val a = inTree(gba, "primary%3AGames%2FGBA%2Fa.gba")
        val b = inTree(gba, "primary%3AGames%2FGBA%2Fb.gba")
        assertEquals(listOf(b), FolderWatch.fresh(listOf(a, b), library = listOf(a), removed = emptySet()))
    }

    @Test
    fun removedGamesStayOut() {
        val a = inTree(gba, "primary%3AGames%2FGBA%2Fa.gba")
        val b = inTree(gba, "primary%3AGames%2FGBA%2Fb.gba")
        val removed = setOf(FolderWatch.documentKey(a))
        assertEquals(listOf(b), FolderWatch.fresh(listOf(a, b), library = emptyList(), removed = removed))
        // Also when it was removed with the URI it had in another folder.
        assertEquals(listOf(b), FolderWatch.fresh(listOf(a, b), library = emptyList(), removed = setOf(inTree(games, "primary%3AGames%2FGBA%2Fa.gba"))))
    }

    @Test
    fun aGameAlreadyAddedThroughAnotherFolderIsNotAddedAgain() {
        val viaParent = inTree(games, "primary%3AGames%2FGBA%2Fa.gba")
        val viaChild = inTree(gba, "primary%3AGames%2FGBA%2Fa.gba")
        assertEquals(emptyList<String>(), FolderWatch.fresh(listOf(viaChild), library = listOf(viaParent), removed = emptySet()))
    }

    @Test
    fun duplicatesInOneScanCountOnce() {
        val a = inTree(gba, "primary%3AGames%2FGBA%2Fa.gba")
        val sameFile = inTree(games, "primary%3AGames%2FGBA%2Fa.gba")
        assertEquals(listOf(a), FolderWatch.fresh(listOf(a, sameFile, a), library = emptyList(), removed = emptySet()))
    }

    @Test
    fun foldersSurviveARestart() {
        val list = listOf(WatchedFolder(games, "Games"), WatchedFolder(gba, "GBA", missing = true))
        assertEquals(list, FolderWatch.decode(FolderWatch.encode(list)))
    }

    @Test
    fun unreadableStoreIsEmpty() {
        assertEquals(emptyList<WatchedFolder>(), FolderWatch.decode(null))
        assertEquals(emptyList<WatchedFolder>(), FolderWatch.decode("not json"))
        assertEquals(listOf(WatchedFolder(gba, gba)), FolderWatch.decode("""[{"uri":"$gba"},{"name":"no uri"},3,{"uri":"$gba","name":"again"}]"""))
    }

    // ---- Quiet rescan: what gets read ----

    private val kb = 1024L

    /** Counts what the scan opens. */
    private class Reads {
        val bios = ArrayList<String>()
        val console = ArrayList<String>()
        val sheets = ArrayList<String>()
    }

    private fun entry(name: String, size: Long) = FolderScan.Entry(name, name, isDir = false, size = size)

    private val folder = listOf(
        entry("Known (USA).bin", 2048 * kb),
        entry("Disc.cue", 1 * kb),
        entry("Disc (Track 1).bin", 4096 * kb),
        entry("Removed.bin", 2048 * kb),
        entry("scph1001.bin", 512 * kb),
        entry("Mystery.bin", 3072 * kb),
        entry("New.gba", 100 * kb),
    )

    private val sheetText = mapOf("Disc.cue" to "FILE \"Disc (Track 1).bin\" BINARY\n  TRACK 01 MODE2/2352\n")

    private fun scan(
        files: List<FolderScan.Entry<String>>,
        known: Set<String>,
        checked: Map<String, FolderWatch.Checked>,
        reads: Reads,
        sheets: Map<String, String> = sheetText,
    ) = FolderWatch.quietScan(
        files,
        key = { it },
        known = known,
        checked = checked,
        opens = { CoreMatch.extensionOf(it) in setOf("bin", "cue", "gba") },
        isBios = { reads.bios += it.name; it.name == "scph1001.bin" },
        knownConsole = { reads.console += it.name; false },
        read = { reads.sheets += it; sheets[it] },
    )

    /** The library's games and their extras, and a removed game. */
    private val known = setOf("Known (USA).bin", "Disc.cue", "Disc (Track 1).bin", "Removed.bin")

    @Test
    fun knownGamesTracksAndRemovedGamesAreNotRead() {
        val reads = Reads()
        val found = scan(folder, known, emptyMap(), reads)
        assertEquals(listOf("New.gba"), found.games.map { it.main.name })
        // Only the new files are checked; the sheet is still read for its tracks.
        assertEquals(listOf("scph1001.bin", "Mystery.bin"), reads.bios)
        assertEquals(listOf("Mystery.bin"), reads.console)
        assertEquals(listOf("Disc.cue"), reads.sheets)
        assertEquals(
            mapOf("scph1001.bin" to FolderWatch.Checked(512 * kb, bios = true), "Mystery.bin" to FolderWatch.Checked(3072 * kb, bios = false)),
            found.learned,
        )
    }

    @Test
    fun aSecondScanWithNothingNewOpensOnlySheets() {
        val first = scan(folder, known, emptyMap(), Reads())
        val reads = Reads()
        val second = scan(folder, known + "New.gba", first.learned, reads)
        assertEquals(emptyList<String>(), second.games.map { it.main.name })
        assertEquals(emptyList<String>(), reads.bios)
        assertEquals(emptyList<String>(), reads.console)
        assertEquals(listOf("Disc.cue"), reads.sheets)
        assertEquals(emptyMap<String, FolderWatch.Checked>(), second.learned)
    }

    @Test
    fun aCheckedFileWithAnotherSizeIsReadAgain() {
        val checked = mapOf(
            "scph1001.bin" to FolderWatch.Checked(512 * kb, bios = true),
            "Mystery.bin" to FolderWatch.Checked(2048 * kb, bios = false),
        )
        val reads = Reads()
        scan(folder, known + "New.gba", checked, reads)
        assertEquals(listOf("Mystery.bin"), reads.bios)
        assertEquals(listOf("Mystery.bin"), reads.console)
    }

    @Test
    fun aCheckedBiosIsLeftOutWithoutReading() {
        val reads = Reads()
        val found = scan(
            listOf(entry("scph1001.bin", 512 * kb)),
            emptySet(),
            mapOf("scph1001.bin" to FolderWatch.Checked(512 * kb, bios = true)),
            reads,
            sheets = emptyMap(),
        )
        assertEquals(emptyList<String>(), found.games)
        assertEquals(emptyList<String>(), reads.bios)
    }

    @Test
    fun aCheckedBinStillBecomesTheTrackOfANewSheet() {
        val files = listOf(entry("Mystery.cue", 1 * kb), entry("Mystery.bin", 3072 * kb))
        val reads = Reads()
        val found = scan(
            files,
            emptySet(),
            mapOf("Mystery.bin" to FolderWatch.Checked(3072 * kb, bios = false)),
            reads,
            sheets = mapOf("Mystery.cue" to "FILE \"Mystery.bin\" BINARY\n"),
        )
        assertEquals(listOf("Mystery.cue" to listOf("Mystery.bin")), found.games.map { g -> g.main.name to g.extras.map { it.name } })
        assertEquals(emptyList<String>(), reads.bios)
    }

    @Test
    fun checkedFilesSurviveARestart() {
        val checked = mapOf("a" to FolderWatch.Checked(512 * kb, bios = true), "b" to FolderWatch.Checked(3, bios = false))
        assertEquals(checked, FolderWatch.decodeChecked(FolderWatch.encodeChecked(checked)))
        assertEquals(emptyMap<String, FolderWatch.Checked>(), FolderWatch.decodeChecked("[]"))
    }

    @Test
    fun aBinRememberedByOtherRulesIsReadAgain() {
        val checked = mapOf("bios" to FolderWatch.Checked(512 * kb, bios = true), "Mystery.bin" to FolderWatch.Checked(3072 * kb, bios = false))
        val raw = FolderWatch.encodeChecked(checked, version = 1)
        assertEquals(checked, FolderWatch.decodeChecked(raw, version = 1))
        // The rules changed: the .bin that named no console is forgotten, the BIOS stays.
        val later = FolderWatch.decodeChecked(raw, version = 2)
        assertEquals(mapOf("bios" to FolderWatch.Checked(512 * kb, bios = true)), later)
        val reads = Reads()
        scan(listOf(entry("Mystery.bin", 3072 * kb)), emptySet(), later, reads, sheets = emptyMap())
        assertEquals(listOf("Mystery.bin"), reads.console)
    }

    @Test
    fun theMemoryFromBeforeTheVersionKeepsOnlyBios() {
        // Written before the rules had a version: the files alone.
        val old = """{"content://a/document/bios":{"size":524288,"bios":true},"content://a/document/sonic.bin":{"size":524288}}"""
        assertEquals(
            mapOf("content://a/document/bios" to FolderWatch.Checked(512 * kb, bios = true)),
            FolderWatch.decodeChecked(old),
        )
        assertEquals(1, FolderWatch.decodeChecked(FolderWatch.encodeChecked(FolderWatch.decodeChecked(old))).size)
    }
}
