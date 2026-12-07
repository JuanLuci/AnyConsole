package com.anyconsole.shell.touch

import kotlin.math.hypot

/**
 * Da velocidade da mira (dedo ou giroscópio) pro analógico direito.
 *
 * Jogo de tiro ignora o analógico perto do centro (a zona morta dele, uns 15
 * a 25%), então um movimento lento do dedo não viraria nada. A curva pula a
 * zona morta: qualquer movimento começa em [antiDeadzone] e o resto do curso
 * vai até 1.
 */
object AimCurve {

    /** Abaixo disso é tremor do dedo ou ruído do sensor: centro. */
    private const val NOISE = 0.01f

    fun shape(x: Float, y: Float, antiDeadzone: Float): Pair<Float, Float> {
        val len = hypot(x, y)
        if (len < NOISE) return 0f to 0f
        val m = antiDeadzone + (1 - antiDeadzone) * len.coerceAtMost(1f)
        return x / len * m to y / len * m
    }
}
