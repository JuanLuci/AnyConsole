package com.anyconsole.shell.library

import org.junit.Assert.assertEquals
import org.junit.Test

class FolderScanTest {

    // Árvore em memória: caminho -> conteúdo (null = pasta).
    private val tree = mapOf(
        "" to null,
        "GBA" to null,
        "GBA/a.gba" to "",
        "GBA/leia.txt" to "",
        ".oculta" to null,
        ".oculta/b.gba" to "",
        "solta.a26" to "",
        "bios.bin" to "nada",
        "DOS" to null,
        "DOS/JOGO.EXE" to "MZ",
        "PS1" to null,
        "PS1/Jogo" to null,
        "PS1/Jogo/Jogo.cue" to "FILE \"Jogo (Track 1).bin\" BINARY\n  TRACK 01 MODE2/2352\n",
        "PS1/Jogo/Jogo (Track 1).bin" to "",
        "PS1/Duplo" to null,
        "PS1/Duplo/Duplo.m3u" to "#EXTM3U\nDuplo (Disc 1).cue\nDuplo (Disc 2).cue\n",
        "PS1/Duplo/Duplo (Disc 1).cue" to "FILE \"Duplo (Disc 1).bin\" BINARY\n",
        "PS1/Duplo/Duplo (Disc 1).bin" to "",
        "PS1/Duplo/Duplo (Disc 2).cue" to "FILE \"Duplo (Disc 2).bin\" BINARY\n",
        "PS1/Duplo/Duplo (Disc 2).bin" to "",
        "PS3" to null,
        "PS3/EBOOT.BIN" to "SCE",
    )

    private fun list(dir: String): List<FolderScan.Entry<String>> = tree.keys
        .filter { it.isNotEmpty() && it.substringBeforeLast('/', "") == dir }
        .map { FolderScan.Entry(it, it.substringAfterLast('/'), tree[it] == null) }

    private val exts = setOf("gba", "a26", "cue", "m3u", "exe", "bin")

    private fun scan(): List<Pair<String, Int>> = FolderScan.folders("", ::list).flatMap { files ->
        FolderScan.games(
            files,
            opens = { CoreMatch.extensionOf(it) in exts },
            knownConsole = { tree[it.ref] == "SCE" },
            read = { tree[it] },
        )
    }.map { it.main.ref to it.extras.size }

    @Test
    fun findsGamesAndKeepsTracksWithTheirSheet() {
        assertEquals(
            listOf(
                "GBA/a.gba" to 0,
                "PS1/Duplo/Duplo.m3u" to 4,
                "PS1/Jogo/Jogo.cue" to 1,
                "PS3/EBOOT.BIN" to 0,
                "solta.a26" to 0,
            ).sortedBy { it.first },
            scan().sortedBy { it.first },
        )
    }

    @Test
    fun stopsAtMaxDepth() {
        val deep = (1..FolderScan.MAX_DEPTH + 2).runningFold("") { acc, i -> if (acc.isEmpty()) "d$i" else "$acc/d$i" }
        val files = deep.map { "$it/x.gba".trimStart('/') }
        val list = { dir: String ->
            val sub = deep.firstOrNull { it.substringBeforeLast('/', "") == dir && it.isNotEmpty() && it != dir }
            listOfNotNull(sub?.let { FolderScan.Entry(it, it.substringAfterLast('/'), true) }) +
                files.filter { it.substringBeforeLast('/', "") == dir }.map { FolderScan.Entry(it, "x.gba", false) }
        }
        // Raiz (nível 0) até o nível MAX_DEPTH: MAX_DEPTH + 1 pastas com jogo.
        assertEquals(FolderScan.MAX_DEPTH + 1, FolderScan.folders("", list).size)
    }
}
