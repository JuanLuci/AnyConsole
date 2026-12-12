package com.anyconsole.shell.library

import java.io.File
import java.io.IOException
import java.util.UUID

/**
 * Where an archive's games are extracted before they are complete: a hidden folder
 * inside `games`. Only an extraction that read everything is moved into the game's
 * folder, so a failed one can't touch a game of the same name that was already there.
 *
 * Doesn't use Android: can be tested on the PC.
 */
internal class Staging private constructor(val dir: File) {

    /** Where the item called [name] is written. */
    fun file(name: String) = File(dir, name)

    /**
     * Moves [files] (written here) into [dest], replacing files of the same name, and
     * removes the staging folder. Returns where each one ended up, in the same order.
     */
    fun commit(files: List<File>, dest: File): List<File> {
        if (!dest.isDirectory && !dest.mkdirs()) throw IOException("can't create $dest")
        val moved = files.distinct().map { f ->
            val target = File(dest, f.name)
            if (target.exists() && !target.delete()) throw IOException("can't replace $target")
            if (!f.renameTo(target)) throw IOException("can't move $f to $target")
            target
        }
        discard()
        return moved
    }

    /** Removes everything written here. */
    fun discard() {
        dir.deleteRecursively()
    }

    companion object {
        private const val PREFIX = ".import-"

        fun start(gamesDir: File): Staging {
            val dir = File(gamesDir, PREFIX + UUID.randomUUID())
            if (!dir.mkdirs()) throw IOException("can't create $dir")
            return Staging(dir)
        }

        /** Removes what an import that never finished (the app was killed) left behind. */
        fun clearLeftovers(gamesDir: File) {
            gamesDir.listFiles()?.filter { it.isDirectory && it.name.startsWith(PREFIX) }?.forEach { it.deleteRecursively() }
        }
    }
}
