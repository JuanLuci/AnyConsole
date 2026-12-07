// SPDX-License-Identifier: MIT
package com.anyconsole.core.testpattern

import android.app.Service
import android.content.Intent
import android.os.IBinder
import android.os.ParcelFileDescriptor
import android.view.Surface
import com.anyconsole.core.CallerCheck
import com.anyconsole.core.ICore
import com.anyconsole.core.InputChannel
import java.nio.ByteBuffer

/**
 * Core de referência: não emula nada, só prova o caminho shell -> core.
 * Desenha um padrão animado, o tamanho da ROM recebida e o input atual.
 *
 * As chamadas AIDL chegam em threads do binder; o renderer é thread-safe.
 */
class TestPatternService : Service() {

    private val renderer = TestPatternRenderer()

    /** Só o shell do AnyConsole pode chamar (o Service é exportado). */
    private val caller by lazy { CallerCheck(this) }

    private val binder = object : ICore.Stub() {
        override fun getApiVersion(): Int {
            caller.enforce()
            return ICore.API_VERSION
        }

        override fun loadGame(rom: ParcelFileDescriptor?) {
            caller.enforce()
            rom?.use { renderer.romSize = it.statSize }
        }

        override fun setSurface(surface: Surface?) {
            caller.enforce()
            renderer.setSurface(surface)
        }

        override fun setInputChannel(channel: ParcelFileDescriptor?) {
            caller.enforce()
            channel?.use { renderer.setInput(InputChannel.open(it)) }
        }

        override fun saveState(): ByteArray {
            caller.enforce()
            return ByteBuffer.allocate(Long.SIZE_BYTES).putLong(renderer.frame).array()
        }

        override fun loadState(state: ByteArray?) {
            caller.enforce()
            if (state != null && state.size == Long.SIZE_BYTES) {
                renderer.frame = ByteBuffer.wrap(state).long
            }
        }

        override fun saveStateTo(file: ParcelFileDescriptor?): Boolean {
            caller.enforce()
            ParcelFileDescriptor.AutoCloseOutputStream(requireNotNull(file)).use { it.write(saveState()) }
            return true
        }

        override fun loadStateFrom(file: ParcelFileDescriptor?): Boolean {
            caller.enforce()
            val state = ParcelFileDescriptor.AutoCloseInputStream(requireNotNull(file)).use { it.readBytes() }
            loadState(state)
            return state.size == Long.SIZE_BYTES
        }

        // Nada a configurar: o padrão de teste não tem som nem opções.
        override fun setOption(key: String?, value: String?) {
            caller.enforce()
        }

        // Nem arquivos extras: o padrão não lê o jogo.
        override fun addFile(name: String?, file: ParcelFileDescriptor?) {
            caller.enforce()
            file?.close()
        }

        // O padrão não tem estado de jogo pra reiniciar.
        override fun reset(): Boolean {
            caller.enforce()
            return false
        }

        override fun getOptions(): String {
            caller.enforce()
            return "[]"
        }

        // Só os frames desenhados: o padrão não tem taxa nativa.
        override fun getStats(): String {
            caller.enforce()
            return "{\"frames\":${renderer.frame}}"
        }

        override fun getRumble(port: Int): Int {
            caller.enforce()
            return -1
        }

        override fun getDiscs(): String {
            caller.enforce()
            return "{}"
        }

        override fun setDisc(index: Int): Boolean {
            caller.enforce()
            return false
        }

        override fun setCheats(codes: Array<out String?>?): Boolean {
            caller.enforce()
            return false
        }

        override fun pollCheevos(): String {
            caller.enforce()
            return "{}"
        }

        override fun answerCheevos(id: Int, status: Int, body: ByteArray?) {
            caller.enforce()
        }

        override fun getCheevos(): String {
            caller.enforce()
            return "{}"
        }
    }

    override fun onBind(intent: Intent?): IBinder = binder

    override fun onUnbind(intent: Intent?): Boolean {
        renderer.setSurface(null)
        return false
    }

    override fun onDestroy() {
        renderer.quit()
        super.onDestroy()
    }
}
