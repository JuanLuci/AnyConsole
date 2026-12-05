// SPDX-License-Identifier: MIT
package com.anyconsole.core.testpattern

import android.app.Service
import android.content.Intent
import android.os.IBinder
import android.os.ParcelFileDescriptor
import android.view.Surface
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

    private val binder = object : ICore.Stub() {
        override fun getApiVersion(): Int = ICore.API_VERSION

        override fun loadGame(rom: ParcelFileDescriptor?) {
            rom?.use { renderer.romSize = it.statSize }
        }

        override fun setSurface(surface: Surface?) {
            renderer.setSurface(surface)
        }

        override fun setInputChannel(channel: ParcelFileDescriptor?) {
            channel?.use { renderer.setInput(InputChannel.open(it)) }
        }

        override fun saveState(): ByteArray =
            ByteBuffer.allocate(Long.SIZE_BYTES).putLong(renderer.frame).array()

        override fun loadState(state: ByteArray?) {
            if (state != null && state.size == Long.SIZE_BYTES) {
                renderer.frame = ByteBuffer.wrap(state).long
            }
        }

        // Nada a configurar: o padrão de teste não tem som nem opções.
        override fun setOption(key: String?, value: String?) = Unit

        // Nem arquivos extras: o padrão não lê o jogo.
        override fun addFile(name: String?, file: ParcelFileDescriptor?) {
            file?.close()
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
