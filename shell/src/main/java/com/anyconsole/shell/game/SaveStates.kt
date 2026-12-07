package com.anyconsole.shell.game

import android.graphics.Bitmap
import android.os.ParcelFileDescriptor
import com.anyconsole.core.ICore
import java.io.File
import java.io.IOException
import java.security.MessageDigest

/**
 * Save states de um jogo: [SLOTS] posições, cada uma um arquivo com o que o
 * core devolveu em `saveState()`, mais o automático (salvo ao sair, pra
 * continuar de onde parou) e as cópias pra desfazer. Ficam em
 * `states/<chave>/`, a chave tirada do jogo e do core (estado de um core
 * não abre em outro). Cada estado pode ter uma miniatura (`.png`) da tela.
 */
class SaveStates(root: File, game: String, core: String) {

    data class Slot(val index: Int, val savedAt: Long?, val thumb: File? = null) {
        val empty: Boolean get() = savedAt == null
    }

    /** O que dá pra desfazer: o último carregar (volta pro antes) ou o último salvar (volta o slot). */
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

    /** Grava de forma atômica: um estado pela metade nunca substitui o anterior. */
    fun save(slot: Int, state: ByteArray) {
        write(slotName(slot)) { it.writeBytes(state); true }
    }

    fun load(slot: Int): ByteArray? = file(slotName(slot)).takeIf { it.isFile }?.readBytes()

    /**
     * Salva o estado do core no slot. False se o core não salva estado.
     * Guarda o que havia no slot pra [undo]. Chamada binder: rodar fora da
     * main thread.
     */
    fun saveFrom(core: ICore, apiVersion: Int, slot: Int): Boolean {
        val name = slotName(slot)
        backup(name, UNDO_SAVE)
        return write(name) { writeState(core, apiVersion, it) }
    }

    /**
     * Carrega o slot no core. False se o slot está vazio ou o core recusou.
     * Antes guarda o estado de agora pra [undo].
     */
    fun loadInto(core: ICore, apiVersion: Int, slot: Int): Boolean {
        val f = file(slotName(slot)).takeIf { it.isFile } ?: return false
        write(UNDO_LOAD) { writeState(core, apiVersion, it) }
        return readState(core, apiVersion, f)
    }

    /** Desfaz o último salvar ou carregar. False se não havia cópia ou o core recusou. */
    fun undo(core: ICore, apiVersion: Int, what: Undo): Boolean = when (what) {
        Undo.Load -> file(UNDO_LOAD).takeIf { it.isFile }?.let { readState(core, apiVersion, it) } ?: false
        is Undo.Save -> {
            restore(UNDO_SAVE, slotName(what.slot))
            true
        }
    }

    /** Copia o estado e a miniatura de [from] pra [to]; sem [from], apaga [to]. */
    private fun backup(from: String, to: String) {
        for ((src, dst) in listOf(file(from) to file(to), thumbFile(from) to thumbFile(to))) {
            if (src.isFile) src.copyTo(dst, overwrite = true) else dst.delete()
        }
    }

    /** Volta a cópia [from] pro lugar [to] (o slot estava vazio: apaga). */
    private fun restore(from: String, to: String) = backup(from, to)

    // ---- Automático: salvo ao sair, carregado ao continuar ----

    fun hasAuto(): Boolean = file(AUTO).isFile

    fun saveAuto(core: ICore, apiVersion: Int): Boolean = write(AUTO) { writeState(core, apiVersion, it) }

    fun loadAuto(core: ICore, apiVersion: Int): Boolean =
        file(AUTO).takeIf { it.isFile }?.let { readState(core, apiVersion, it) } ?: false

    // ---- Miniaturas ----

    /** Miniatura do slot (ou do automático com `slot` null), largura até [THUMB_WIDTH]. */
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

    /** [fill] escreve o arquivo temporário; só vira o estado se der certo. */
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

        /** A chave do core como o jogo a usa: o baixado ou pacote/serviço do plugin. */
        fun coreKey(runtimeId: String?, packageName: String?, serviceName: String?): String =
            runtimeId ?: "$packageName/$serviceName"
    }
}
