package com.anyconsole.shell

import com.anyconsole.core.ICore

/**
 * D-pad from the controller axes. Many Bluetooth controllers send the
 * d-pad as a HAT axis (`AXIS_HAT_X/Y`, -1, 0 or 1) instead of keys, and
 * the left stick also acts as a d-pad (as on Windows), because old
 * consoles only have a digital d-pad.
 */
object PadAxes {

    /** Same threshold as Windows (11500 of 32767). */
    const val STICK_THRESHOLD = 0.35f
    private const val HAT_THRESHOLD = 0.5f

    fun dpad(hatX: Float, hatY: Float, stickX: Float, stickY: Float): Int {
        var bits = 0
        if (hatX < -HAT_THRESHOLD || stickX < -STICK_THRESHOLD) bits = bits or ICore.BUTTON_LEFT
        if (hatX > HAT_THRESHOLD || stickX > STICK_THRESHOLD) bits = bits or ICore.BUTTON_RIGHT
        // On Android the Y axis grows downward.
        if (hatY < -HAT_THRESHOLD || stickY < -STICK_THRESHOLD) bits = bits or ICore.BUTTON_UP
        if (hatY > HAT_THRESHOLD || stickY > STICK_THRESHOLD) bits = bits or ICore.BUTTON_DOWN
        return bits
    }
}
