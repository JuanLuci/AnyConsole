// SPDX-License-Identifier: MIT
package com.anyconsole.core

import android.os.ParcelFileDescriptor
import java.io.Closeable

/**
 * Shared memory input channel (implemented in Rust, `runtime/ipc`).
 *
 * - Shell: [create], [write] on every controller event and [fileDescriptor] to
 *   send to the core via `ICore.setInputChannel`.
 * - Core: [open] with the received descriptor; once per frame, [poll] and then
 *   [buttons], [axis] and [timeNs].
 *
 * Not thread-safe: each instance must be used (and closed) by one thread
 * at a time.
 */
class InputChannel private constructor(private var handle: Long) : Closeable {

    /** Duplicates the region's descriptor, to send to the core. The receiver closes it. */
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
        /** Pointing finger, from 0 to 1 on the screen (x to the right, y down); valid with [POINTER_DOWN]. */
        pointerX: Float = 0f,
        pointerY: Float = 0f,
        pointerFlags: Int = 0,
    ): Boolean = InputNative.write(checkOpen(), port, buttons, lx, ly, rx, ry, l2, r2, pointerX, pointerY, pointerFlags)

    /**
     * The controller's motion, apart from [write] (at the sensors' pace):
     * accelerometer in g and gyroscope in rad/s, already on the axes the core
     * expects (see ICore.OPTION_MOTION). An older adapter ignores it.
     */
    fun writeMotion(port: Int, ax: Float, ay: Float, az: Float, gx: Float, gy: Float, gz: Float): Boolean =
        InputNative.writeMotion(checkOpen(), port, ax, ay, az, gx, gy, gz)

    /** Takes a consistent snapshot of the port. false = the shell stalled in the middle of a write. */
    fun poll(port: Int): Boolean = InputNative.poll(checkOpen(), port)

    /** From the last [poll]. `ICore.BUTTON_*` mask. */
    val buttons: Int get() = InputNative.buttons(checkOpen())

    /** From the last [poll]. Indices [AXIS_LX]..[AXIS_R2], from -1 to 1 (triggers from 0 to 1). */
    fun axis(index: Int): Float = InputNative.axis(checkOpen(), index)

    /** From the last [poll]: CLOCK_MONOTONIC (ns) of when the shell wrote it. */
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

        /** `pointerFlags`: a finger pointing (Wii, light gun). */
        const val POINTER_DOWN = 1

        /** Shell side. null if the system refuses to create the region. */
        fun create(): InputChannel? = InputNative.create().takeIf { it != 0L }?.let(::InputChannel)

        /** Core side. null if the descriptor is not a valid channel. Does not close [pfd]. */
        fun open(pfd: ParcelFileDescriptor): InputChannel? =
            InputNative.open(pfd.fd).takeIf { it != 0L }?.let(::InputChannel)

        /** CLOCK_MONOTONIC in ns, the same clock as [timeNs]. */
        fun nowNs(): Long = InputNative.nowNs()
    }
}

/** Native functions from `runtime/ipc/src/jni.rs`. */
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
    @JvmStatic external fun writeMotion(
        handle: Long, port: Int,
        ax: Float, ay: Float, az: Float, gx: Float, gy: Float, gz: Float,
    ): Boolean
    @JvmStatic external fun poll(handle: Long, port: Int): Boolean
    @JvmStatic external fun buttons(handle: Long): Int
    @JvmStatic external fun axis(handle: Long, index: Int): Float
    @JvmStatic external fun timeNs(handle: Long): Long
    @JvmStatic external fun nowNs(): Long
    @JvmStatic external fun close(handle: Long)
}
