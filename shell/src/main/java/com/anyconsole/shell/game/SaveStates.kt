package com.anyconsole.shell.game

import android.os.ParcelFileDescriptor
import com.anyconsole.core.ICore
import java.io.File
import java.io.IOException
import java.security.MessageDigest

/**
 * Save states de um jogo: [SLOTS] posições, cada uma um arquivo com o que o
 * core devolveu em `saveState()`. Ficam em `states/<chave>/`, a chave tirada
 * do jogo e do core (estado de um core não abre em outro).
 */
class SaveStates(root: File, game: String, core: String) {

    data class Slot(val index: Int, val savedAt: Long?) {
        val empty: Boolean get() = savedAt == null
    }

    val dir = File(root, key(game, core))

    fun slots(): List<Slot> = (0 until SLOTS).map { i ->
        val f = file(i)
        Slot(i, if (f.isFile) f.lastModified() else null)
    }

    /** Grava de forma atômica: um estado pela metade nunca substitui o anterior. */
    fun save(slot: Int, state: ByteArray) {
        write(slot) { it.writeBytes(state); true }
    }

    fun load(slot: Int): ByteArray? = file(slot).takeIf { it.isFile }?.readBytes()

    /**
     * Salva o estado do core no slot. False se o core não salva estado.
     * Chamada binder: rodar fora da main thread.
     */
    fun saveFrom(core: ICore, apiVersion: Int, slot: Int): Boolean = write(slot) { writeState(core, apiVersion, it) }

    /** Carrega o slot no core. False se o slot está vazio ou o core recusou. */
    fun loadInto(core: ICore, apiVersion: Int, slot: Int): Boolean =
        file(slot).takeIf { it.isFile }?.let { readState(core, apiVersion, it) } ?: false

    /** [fill] escreve o arquivo temporário; só vira o slot se der certo. */
    private fun write(slot: Int, fill: (File) -> Boolean): Boolean {
        require(slot in 0 until SLOTS)
        dir.mkdirs()
        val tmp = File(dir, "slot$slot.tmp")
        if (!fill(tmp)) {
            tmp.delete()
            return false
        }
        val target = file(slot)
        if (!tmp.renameTo(target)) {
            target.delete()
            if (!tmp.renameTo(target)) throw IOException("não deu pra gravar o slot ${slot + 1}")
        }
        return true
    }

    private fun file(slot: Int) = File(dir, "slot$slot.state")

    companion object {
        const val SLOTS = 4

        /**
         * O estado do core em [file]. Da API 6 em diante o core escreve direto
         * no arquivo; antes vinha tudo numa chamada binder (limite de ~1 MB).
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

        /** Carrega [file] no core. */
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
    }
}
