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
 * Vibração do jogo (API 7, [ICore.getRumble]): pergunta ao core umas 25 vezes
 * por segundo, numa thread própria (o [ICore] aceita chamadas de qualquer
 * thread, e a do core fica ocupada em save state), e liga o motor do controle
 * físico de cada jogador; o jogador 1 sem controle vibra o celular.
 *
 * O core que responde -1 não vibra: para de perguntar até [start] de novo.
 */
class Rumble(context: Context, private val core: () -> ICore?) {

    private val phone: Vibrator? = if (Build.VERSION.SDK_INT >= 31) {
        context.getSystemService(VibratorManager::class.java)?.defaultVibrator
    } else {
        @Suppress("DEPRECATION")
        context.getSystemService(Vibrator::class.java)
    }

    /** Controle físico de cada jogador (-1: nenhum). */
    @Volatile var pads: IntArray = IntArray(InputChannel.PORTS) { -1 }

    private var thread: HandlerThread? = null
    private var handler: Handler? = null

    /** O que está tocando agora (0 a 255) e em qual motor, por jogador. */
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
                // Jogador 2 em diante só com controle: o celular é do jogador 1.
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
     * Começa a perguntar (jogo rodando, menu fechado). Chamar de novo pergunta
     * outra vez: depois do load o core já sabe se vibra.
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

    /** Para e desliga o motor (menu, pausa, fim). */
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
        // Um pulso longo renovado antes do fim: mudar a força a cada leitura
        // reinicia o motor e ele "engasga".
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
         * Do valor do core ((forte << 8) | fraca, 0 a 255 cada) pra força de
         * um motor só (0 a 255). O fraco sozinho vibra menos.
         */
        fun amplitude(value: Int): Int {
            if (value <= 0) return 0
            val strong = value shr 8 and 0xFF
            val weak = value and 0xFF
            return maxOf(strong, (weak * 2 / 3f).roundToInt())
        }
    }
}
