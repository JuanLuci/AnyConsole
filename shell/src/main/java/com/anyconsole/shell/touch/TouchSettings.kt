package com.anyconsole.shell.touch

import android.content.Context
import android.content.SharedPreferences

/** Preferências do controle na tela, valem pra todos os jogos. */
class TouchSettings(private val prefs: SharedPreferences) {

    constructor(context: Context) : this(context.getSharedPreferences("touch", Context.MODE_PRIVATE))

    /** Opacidade do controle, um de [OPACITIES]. */
    var opacity: Float
        get() = prefs.getFloat("opacity", 1f).let { o -> OPACITIES.minBy { kotlin.math.abs(it - o) } }
        set(value) = prefs.edit().putFloat("opacity", value).apply()

    /** Vibrar ao apertar um botão. */
    var haptics: Boolean
        get() = prefs.getBoolean("haptics", true)
        set(value) = prefs.edit().putBoolean("haptics", value).apply()

    /** A opacidade seguinte, voltando à primeira no fim. */
    fun nextOpacity(): Float = OPACITIES[(OPACITIES.indexOf(opacity) + 1) % OPACITIES.size]

    companion object {
        val OPACITIES = listOf(0.25f, 0.5f, 0.75f, 1f)
    }
}
