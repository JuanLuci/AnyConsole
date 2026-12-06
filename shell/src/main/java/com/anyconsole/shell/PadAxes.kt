package com.anyconsole.shell

import com.anyconsole.core.ICore

/**
 * Direcional a partir dos eixos do controle. Muitos controles Bluetooth
 * mandam o direcional como eixo HAT (`AXIS_HAT_X/Y`, -1, 0 ou 1) em vez de
 * tecla, e o analógico esquerdo também vira direcional (como no Windows),
 * porque os consoles antigos só têm direcional digital.
 */
object PadAxes {

    /** Mesmo limite do Windows (11500 de 32767). */
    const val STICK_THRESHOLD = 0.35f
    private const val HAT_THRESHOLD = 0.5f

    fun dpad(hatX: Float, hatY: Float, stickX: Float, stickY: Float): Int {
        var bits = 0
        if (hatX < -HAT_THRESHOLD || stickX < -STICK_THRESHOLD) bits = bits or ICore.BUTTON_LEFT
        if (hatX > HAT_THRESHOLD || stickX > STICK_THRESHOLD) bits = bits or ICore.BUTTON_RIGHT
        // No Android o eixo Y cresce pra baixo.
        if (hatY < -HAT_THRESHOLD || stickY < -STICK_THRESHOLD) bits = bits or ICore.BUTTON_UP
        if (hatY > HAT_THRESHOLD || stickY > STICK_THRESHOLD) bits = bits or ICore.BUTTON_DOWN
        return bits
    }
}
