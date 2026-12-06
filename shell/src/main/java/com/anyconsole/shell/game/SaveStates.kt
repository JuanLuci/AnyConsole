package com.anyconsole.shell.game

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
        require(slot in 0 until SLOTS)
        dir.mkdirs()
        val tmp = File(dir, "slot$slot.tmp")
        tmp.writeBytes(state)
        val target = file(slot)
        if (!tmp.renameTo(target)) {
            target.delete()
            if (!tmp.renameTo(target)) throw IOException("não deu pra gravar o slot ${slot + 1}")
        }
    }

    fun load(slot: Int): ByteArray? = file(slot).takeIf { it.isFile }?.readBytes()

    private fun file(slot: Int) = File(dir, "slot$slot.state")

    companion object {
        const val SLOTS = 4

        fun key(game: String, core: String): String =
            MessageDigest.getInstance("SHA-256").digest("$core\n$game".toByteArray())
                .take(10).joinToString("") { "%02x".format(it) }
    }
}
