package com.anyconsole.shell.game

import android.graphics.Bitmap
import android.os.ParcelFileDescriptor
import com.anyconsole.core.ICore
import java.io.File
import java.io.IOException
import java.security.MessageDigest

/**
 * A game's save states: [SLOTS] positions, each a file with what the
 * core returned from `saveState()`, plus the auto one (saved on exit, to
 * continue where you left off) and the copies for undo. They live in
 * `states/<key>/`, the key taken from the game and the core (one core's state
 * doesn't open in another). Each state can have a screen thumbnail (`.png`).
 */
class SaveStates(root: File, game: String, core: String) {

    data class Slot(val index: Int, val savedAt: Long?, val thumb: File? = null) {
        val empty: Boolean get() = savedAt == null
    }

    /** What can be undone: the last load (goes back to before) or the last save (restores the slot). */
    sealed interface Undo {
        data object Load : Undo
        data class Save(val slot: Int) : Undo
    }

    val dir = File(root, key(game, core))

    fun slots(): List<Slot> = (0 until SLOTS).map { i ->
        val f = file(slotName(i))
        val thumb = thumbFile(slotName(i)).takeIf { f.isFile && it.isFile }
        Slot(i, if (f.isFile) f.lastModified() else null, thumb)
    }

    /** Writes atomically: a half-written state never replaces the previous one. */
    fun save(slot: Int, state: ByteArray) {
        write(slotName(slot)) { it.writeBytes(state); true }
    }

    fun load(slot: Int): ByteArray? = file(slotName(slot)).takeIf { it.isFile }?.readBytes()

    /**
     * Saves the core's state to the slot. False if the core doesn't save states.
     * Keeps what was in the slot for [undo]. Binder call: run it off the
     * main thread.
     */
    fun saveFrom(core: ICore, apiVersion: Int, slot: Int): Boolean {
        val name = slotName(slot)
        backup(name, UNDO_SAVE)
        return write(name) { writeState(core, apiVersion, it) }
    }

    /**
     * Loads the slot into the core. False if the slot is empty or the core refused.
     * First keeps the current state for [undo].
     */
    fun loadInto(core: ICore, apiVersion: Int, slot: Int): Boolean {
        val f = file(slotName(slot)).takeIf { it.isFile } ?: return false
        write(UNDO_LOAD) { writeState(core, apiVersion, it) }
        return readState(core, apiVersion, f)
    }

    /** Undoes the last save or load. False if there was no copy or the core refused. */
    fun undo(core: ICore, apiVersion: Int, what: Undo): Boolean = when (what) {
        Undo.Load -> file(UNDO_LOAD).takeIf { it.isFile }?.let { readState(core, apiVersion, it) } ?: false
        is Undo.Save -> {
            restore(UNDO_SAVE, slotName(what.slot))
            true
        }
    }

    /** Copies the state and thumbnail from [from] to [to]; without [from], deletes [to]. */
    private fun backup(from: String, to: String) {
        for ((src, dst) in listOf(file(from) to file(to), thumbFile(from) to thumbFile(to))) {
            if (src.isFile) src.copyTo(dst, overwrite = true) else dst.delete()
        }
    }

    /** Puts the copy [from] back in place of [to] (the slot was empty: deletes it). */
    private fun restore(from: String, to: String) = backup(from, to)

    // ---- Auto: saved on exit, loaded on continue ----

    fun hasAuto(): Boolean = file(AUTO).isFile

    fun saveAuto(core: ICore, apiVersion: Int): Boolean = write(AUTO) { writeState(core, apiVersion, it) }

    fun loadAuto(core: ICore, apiVersion: Int): Boolean =
        file(AUTO).takeIf { it.isFile }?.let { readState(core, apiVersion, it) } ?: false

    // ---- Thumbnails ----

    /** Thumbnail of the slot (or of the auto state with `slot` null), width up to [THUMB_WIDTH]. */
    fun saveThumb(slot: Int?, frame: Bitmap) {
        val name = slot?.let(::slotName) ?: AUTO
        dir.mkdirs()
        val scale = (THUMB_WIDTH.toFloat() / frame.width).coerceAtMost(1f)
        val small = if (scale < 1f) {
            Bitmap.createScaledBitmap(frame, THUMB_WIDTH, (frame.height * scale).toInt().coerceAtLeast(1), true)
        } else {
            frame
        }
        val tmp = File(dir, "$name.png.tmp")
        tmp.outputStream().use { small.compress(Bitmap.CompressFormat.PNG, 100, it) }
        if (small !== frame) small.recycle()
        tmp.renameTo(thumbFile(name))
    }

    /** [fill] writes the temporary file; it only becomes the state if that succeeds. */
    private fun write(name: String, fill: (File) -> Boolean): Boolean {
        dir.mkdirs()
        val tmp = File(dir, "$name.tmp")
        if (!fill(tmp)) {
            tmp.delete()
            return false
        }
        val target = file(name)
        if (!tmp.renameTo(target)) {
            target.delete()
            if (!tmp.renameTo(target)) throw IOException("não deu pra gravar $name")
        }
        return true
    }

    private fun slotName(slot: Int): String {
        require(slot in 0 until SLOTS)
        return "slot$slot"
    }

    private fun file(name: String) = File(dir, "$name.state")

    private fun thumbFile(name: String) = File(dir, "$name.png")

    companion object {
        const val SLOTS = 4
        private const val AUTO = "auto"
        private const val UNDO_LOAD = "undo-load"
        private const val UNDO_SAVE = "undo-save"
        const val THUMB_WIDTH = 320

        /**
         * The core's state into [file]. From API 6 on the core writes straight
         * to the file; before, it all came in one binder call (~1 MB limit).
         */
        fun writeState(core: ICore, apiVersion: Int, file: File): Boolean {
            if (apiVersion >= 6) {
                val pfd = ParcelFileDescriptor.open(
                    file,
                    ParcelFileDescriptor.MODE_WRITE_ONLY or ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE,
                )
                return pfd.use { core.saveStateTo(it) } && file.length() > 0
            }
            val state = core.saveState() ?: return false
            file.writeBytes(state)
            return true
        }

        /** Loads [file] into the core. */
        fun readState(core: ICore, apiVersion: Int, file: File): Boolean {
            if (apiVersion >= 6) {
                return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { core.loadStateFrom(it) }
            }
            core.loadState(file.readBytes())
            return true
        }

        fun key(game: String, core: String): String =
            MessageDigest.getInstance("SHA-256").digest("$core\n$game".toByteArray())
                .take(10).joinToString("") { "%02x".format(it) }

        /** The core key as the game uses it: the downloaded one or the plugin's package/service. */
        fun coreKey(runtimeId: String?, packageName: String?, serviceName: String?): String =
            runtimeId ?: "$packageName/$serviceName"
    }
}
