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
 * Reference core: emulates nothing, only proves the shell -> core path.
 * Draws an animated pattern, the size of the received ROM and the current input.
 *
 * AIDL calls arrive on binder threads; the renderer is thread-safe.
 */
class TestPatternService : Service() {

    private val renderer = TestPatternRenderer()

    /** Only the AnyConsole shell may call (the Service is exported). */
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

        // Nothing to configure: the test pattern has no sound and no options.
        override fun setOption(key: String?, value: String?) {
            caller.enforce()
        }

        // No extra files either: the pattern does not read the game.
        override fun addFile(name: String?, file: ParcelFileDescriptor?) {
            caller.enforce()
            file?.close()
        }

        // The pattern has no game state to reset.
        override fun reset(): Boolean {
            caller.enforce()
            return false
        }

        override fun getOptions(): String {
            caller.enforce()
            return "[]"
        }

        // Only the frames drawn: the pattern has no native rate.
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

        override fun setGpuDriver(id: String?, zip: ParcelFileDescriptor?): Boolean {
            caller.enforce()
            zip?.close()
            return false
        }

        // No game to play online.
        override fun netplayStart(
            players: Int, localPlayer: Int, inputDelay: Int, window: Int,
            state: ParcelFileDescriptor?, sendState: Boolean,
        ): Boolean {
            caller.enforce()
            state?.close()
            return false
        }

        override fun netplayStop() {
            caller.enforce()
        }

        override fun netplayPush(lines: String?) {
            caller.enforce()
        }

        override fun netplayPull(): String {
            caller.enforce()
            return ""
        }

        // No sound to stream.
        override fun streamAudioStart(): Int {
            caller.enforce()
            return 0
        }

        override fun streamAudioPull(): ByteArray {
            caller.enforce()
            return ByteArray(0)
        }

        override fun streamAudioStop() {
            caller.enforce()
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
