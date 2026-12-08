package com.anyconsole.shell.game

import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.RemoteException
import android.os.SystemClock
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.view.InputDevice
import com.anyconsole.core.ICore
import com.anyconsole.core.InputChannel
import kotlin.math.roundToInt

/**
 * Game vibration (API 7, [ICore.getRumble]): asks the core about 25 times
 * per second, on its own thread (the [ICore] accepts calls from any
 * thread, and the core thread gets busy with save states), and drives the motor
 * of each player's physical controller; player 1 without a controller vibrates the phone.
 *
 * A core that answers -1 doesn't vibrate: stops asking until [start] again.
 */
class Rumble(context: Context, private val core: () -> ICore?) {

    private val phone: Vibrator? = if (Build.VERSION.SDK_INT >= 31) {
        context.getSystemService(VibratorManager::class.java)?.defaultVibrator
    } else {
        @Suppress("DEPRECATION")
        context.getSystemService(Vibrator::class.java)
    }

    /** Each player's physical controller (-1: none). */
    @Volatile var pads: IntArray = IntArray(InputChannel.PORTS) { -1 }

    private var thread: HandlerThread? = null
    private var handler: Handler? = null

    /** What is playing now (0 to 255) and on which motor, per player. */
    private class Motor {
        var playing = 0
        var on: Vibrator? = null
        var renewAt = 0L
    }

    private val motors = Array(InputChannel.PORTS) { Motor() }

    private val tick = object : Runnable {
        override fun run() {
            val c = core() ?: return stopAll()
            val pads = pads
            for (port in motors.indices) {
                // Player 2 onward only with a controller: the phone belongs to player 1.
                if (port > 0 && pads.getOrElse(port) { -1 } < 0) {
                    stopMotor(motors[port])
                    continue
                }
                val value = try {
                    c.getRumble(port)
                } catch (e: RemoteException) {
                    return stopAll()
                } catch (e: RuntimeException) {
                    return stopAll()
                }
                if (value < 0) return stopAll()
                play(motors[port], target(pads.getOrElse(port) { -1 }, phoneFallback = port == 0), amplitude(value))
            }
            handler?.postDelayed(this, POLL_MS)
        }
    }

    /**
     * Starts asking (game running, menu closed). Calling it again asks
     * once more: after the load the core knows whether it vibrates.
     */
    @Synchronized
    fun start() {
        val h = handler ?: run {
            val t = HandlerThread("rumble").also { it.start() }
            thread = t
            Handler(t.looper).also { handler = it }
        }
        h.removeCallbacks(tick)
        h.post(tick)
    }

    /** Stops and turns off the motor (menu, pause, end). */
    @Synchronized
    fun stop() {
        val h = handler ?: return
        h.removeCallbacks(tick)
        h.post { stopAll() }
        thread?.quitSafely()
        thread = null
        handler = null
    }

    private fun target(padId: Int, phoneFallback: Boolean): Vibrator? {
        val pad = padId.takeIf { it >= 0 }?.let(InputDevice::getDevice)
        val padMotor = when {
            pad == null -> null
            Build.VERSION.SDK_INT >= 31 -> pad.vibratorManager.defaultVibrator
            else -> @Suppress("DEPRECATION") pad.vibrator
        }
        return padMotor?.takeIf { it.hasVibrator() } ?: phone?.takeIf { phoneFallback && it.hasVibrator() }
    }

    private fun play(m: Motor, to: Vibrator?, amp: Int) {
        if (amp == 0 || to == null) return stopMotor(m)
        val now = SystemClock.uptimeMillis()
        if (amp == m.playing && to === m.on && now < m.renewAt) return
        if (m.on != null && m.on !== to) m.on?.cancel()
        // A long pulse renewed before it ends: changing the strength on every reading
        // restarts the motor and it "stutters".
        to.vibrate(VibrationEffect.createOneShot(PULSE_MS, if (to.hasAmplitudeControl()) amp else VibrationEffect.DEFAULT_AMPLITUDE))
        m.playing = amp
        m.on = to
        m.renewAt = now + PULSE_MS - 4 * POLL_MS
    }

    private fun stopMotor(m: Motor) {
        if (m.playing != 0) m.on?.cancel()
        m.playing = 0
        m.on = null
    }

    private fun stopAll() = motors.forEach(::stopMotor)

    companion object {
        private const val POLL_MS = 40L
        private const val PULSE_MS = 1000L

        /**
         * From the core's value ((strong << 8) | weak, 0 to 255 each) to the strength of
         * a single motor (0 to 255). The weak one alone vibrates less.
         */
        fun amplitude(value: Int): Int {
            if (value <= 0) return 0
            val strong = value shr 8 and 0xFF
            val weak = value and 0xFF
            return maxOf(strong, (weak * 2 / 3f).roundToInt())
        }
    }
}
