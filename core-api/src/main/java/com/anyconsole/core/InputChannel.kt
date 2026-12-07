// SPDX-License-Identifier: MIT
package com.anyconsole.core

import android.os.ParcelFileDescriptor
import java.io.Closeable

/**
 * Canal de input por shared memory (implementado em Rust, `runtime/ipc`).
 *
 * - Shell: [create], [write] a cada evento de controle e [fileDescriptor] pra
 *   mandar ao core via `ICore.setInputChannel`.
 * - Core: [open] com o descritor recebido; uma vez por frame, [poll] e depois
 *   [buttons], [axis] e [timeNs].
 *
 * Não é thread-safe: cada instância deve ser usada (e fechada) por uma thread
 * de cada vez.
 */
class InputChannel private constructor(private var handle: Long) : Closeable {

    /** Duplica o descritor da região, pra mandar ao core. Quem recebe fecha. */
    fun fileDescriptor(): ParcelFileDescriptor = ParcelFileDescriptor.fromFd(InputNative.fd(checkOpen()))

    fun write(
        port: Int,
        buttons: Int,
        lx: Float = 0f,
        ly: Float = 0f,
        rx: Float = 0f,
        ry: Float = 0f,
        l2: Float = 0f,
        r2: Float = 0f,
        /** Dedo apontando, de 0 a 1 na tela (x pra direita, y pra baixo); vale com [POINTER_DOWN]. */
        pointerX: Float = 0f,
        pointerY: Float = 0f,
        pointerFlags: Int = 0,
    ): Boolean = InputNative.write(checkOpen(), port, buttons, lx, ly, rx, ry, l2, r2, pointerX, pointerY, pointerFlags)

    /** Tira um retrato consistente da porta. false = shell travou no meio de uma escrita. */
    fun poll(port: Int): Boolean = InputNative.poll(checkOpen(), port)

    /** Do último [poll]. Máscara `ICore.BUTTON_*`. */
    val buttons: Int get() = InputNative.buttons(checkOpen())

    /** Do último [poll]. Índices [AXIS_LX]..[AXIS_R2], de -1 a 1 (gatilhos de 0 a 1). */
    fun axis(index: Int): Float = InputNative.axis(checkOpen(), index)

    /** Do último [poll]: CLOCK_MONOTONIC (ns) de quando o shell escreveu. */
    val timeNs: Long get() = InputNative.timeNs(checkOpen())

    override fun close() {
        val h = handle
        handle = 0
        if (h != 0L) InputNative.close(h)
    }

    private fun checkOpen(): Long = handle.also { check(it != 0L) { "InputChannel fechado" } }

    companion object {
        const val PORTS = 4
        const val AXIS_LX = 0
        const val AXIS_LY = 1
        const val AXIS_RX = 2
        const val AXIS_RY = 3
        const val AXIS_L2 = 4
        const val AXIS_R2 = 5

        /** `pointerFlags`: um dedo apontando (Wii, pistola). */
        const val POINTER_DOWN = 1

        /** Lado do shell. null se o sistema recusar criar a região. */
        fun create(): InputChannel? = InputNative.create().takeIf { it != 0L }?.let(::InputChannel)

        /** Lado do core. null se o descritor não for um canal válido. Não fecha [pfd]. */
        fun open(pfd: ParcelFileDescriptor): InputChannel? =
            InputNative.open(pfd.fd).takeIf { it != 0L }?.let(::InputChannel)

        /** CLOCK_MONOTONIC em ns, o mesmo relógio de [timeNs]. */
        fun nowNs(): Long = InputNative.nowNs()
    }
}

/** Funções nativas de `runtime/ipc/src/jni.rs`. */
internal object InputNative {
    init {
        System.loadLibrary("anyconsole_ipc")
    }

    @JvmStatic external fun create(): Long
    @JvmStatic external fun open(fd: Int): Long
    @JvmStatic external fun fd(handle: Long): Int
    @JvmStatic external fun write(
        handle: Long, port: Int, buttons: Int,
        lx: Float, ly: Float, rx: Float, ry: Float, l2: Float, r2: Float,
        px: Float, py: Float, pointerFlags: Int,
    ): Boolean
    @JvmStatic external fun poll(handle: Long, port: Int): Boolean
    @JvmStatic external fun buttons(handle: Long): Int
    @JvmStatic external fun axis(handle: Long, index: Int): Float
    @JvmStatic external fun timeNs(handle: Long): Long
    @JvmStatic external fun nowNs(): Long
    @JvmStatic external fun close(handle: Long)
}
