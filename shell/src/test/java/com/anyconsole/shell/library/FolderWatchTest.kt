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
}
