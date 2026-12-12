package com.anyconsole.shell.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** Games are extracted aside and only moved into place when complete ([Staging]). */
class StagingTest {

    @get:Rule
    val tmp = TemporaryFolder()

    private fun gamesWithAnExistingGame(): Pair<File, File> {
        val games = tmp.newFolder("games")
        val game = File(games, "Game").apply { mkdirs() }
        File(game, "Game (USA).cue").writeText("old cue")
        File(game, "Game (USA).bin").writeText("old track")
        return games to game
    }

    @Test
    fun aFailedImportLeavesTheExistingGameAsItWas() {
        val (games, game) = gamesWithAnExistingGame()
        val staging = Staging.start(games)
        // The same names, written before the archive turned out to be damaged.
        staging.file("Game (USA).cue").writeText("new cue")
        staging.file("Game (USA).bin").writeText("half a tra")
        staging.discard()

        assertEquals("old cue", File(game, "Game (USA).cue").readText())
        assertEquals("old track", File(game, "Game (USA).bin").readText())
        assertEquals(listOf("Game"), games.list()!!.toList())
    }

    @Test
    fun aCompleteImportReplacesTheFilesAndKeepsTheOthers() {
        val (games, game) = gamesWithAnExistingGame()
        File(game, "Game (USA).srm").writeText("save")
        val staging = Staging.start(games)
        val written = listOf(staging.file("Game (USA).cue"), staging.file("Game (USA).bin"))
        written[0].writeText("new cue")
        written[1].writeText("new track")

        val placed = staging.commit(written, game)

        assertEquals(listOf(File(game, "Game (USA).cue"), File(game, "Game (USA).bin")), placed)
        assertEquals("new cue", placed[0].readText())
        assertEquals("new track", placed[1].readText())
        assertEquals("save", File(game, "Game (USA).srm").readText())
        assertEquals(listOf("Game"), games.list()!!.toList())
    }

    @Test
    fun commitCreatesTheGameFolder() {
        val games = tmp.newFolder("games")
        val staging = Staging.start(games)
        val f = staging.file("Jogo.gba").apply { writeText("x") }
        val dest = File(games, "Jogo")
        assertEquals(listOf(File(dest, "Jogo.gba")), staging.commit(listOf(f), dest))
        assertTrue(File(dest, "Jogo.gba").isFile)
    }

    @Test
    fun leftoversOfAKilledImportAreCleared() {
        val (games, game) = gamesWithAnExistingGame()
        val left = Staging.start(games)
        left.file("Game (USA).bin").writeText("half")
        File(games, ".nomedia").writeText("")

        Staging.clearLeftovers(games)

        assertFalse(left.dir.exists())
        assertTrue(game.isDirectory)
        assertTrue(File(games, ".nomedia").exists())
    }
}
