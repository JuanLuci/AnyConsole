package com.anyconsole.shell.touch

import kotlin.math.hypot
import kotlin.math.pow

/**
 * From the aim speed (finger or gyroscope) to the right stick.
 *
 * Shooters ignore the stick near the center (their dead zone, around 15
 * to 25%), so a slow finger movement would turn into nothing. The curve skips
 * the dead zone: any movement starts at [antiDeadzone] and the rest of the travel
 * goes up to 1. With [shape]'s `curve` > 1 the middle of the travel grows more slowly:
 * slow movement gets more precise and fast movement still reaches the end.
 */
object AimCurve {

    /** Below this it's finger tremor or sensor noise: center. */
    private const val NOISE = 0.01f

    fun shape(x: Float, y: Float, antiDeadzone: Float, curve: Float = 1f): Pair<Float, Float> {
        val len = hypot(x, y)
        if (len < NOISE) return 0f to 0f
        val m = antiDeadzone + (1 - antiDeadzone) * len.coerceAtMost(1f).pow(curve)
        return x / len * m to y / len * m
    }
}
