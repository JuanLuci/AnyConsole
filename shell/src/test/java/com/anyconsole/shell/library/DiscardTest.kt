package com.anyconsole.shell.library

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** An extraction that fails leaves no part of a game behind ([Importer.discard]). */
class DiscardTest {

    @get:Rule
    val tmp = TemporaryFolder()

    @Test
    fun removesEveryFileWrittenAndTheEmptyFolder() {
        val dest = tmp.newFolder("Jogo")
        val written = listOf(File(dest, "Jogo (USA).cue"), File(dest, "Jogo (USA).bin")).onEach { it.writeText("x") }
        Importer.discard(written, dest)
        assertFalse(written.any { it.exists() })
        assertFalse(dest.exists())
    }

    @Test
    fun keepsAFolderThatHadOtherFiles() {
        val dest = tmp.newFolder("Jogo")
        val older = File(dest, "save.srm").apply { writeText("x") }
        val written = listOf(File(dest, "Jogo (USA).bin").apply { writeText("x") })
        Importer.discard(written, dest)
        assertTrue(older.exists())
        assertFalse(written.single().exists())
    }
}
