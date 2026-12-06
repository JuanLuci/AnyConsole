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

    /** Layout editado de um console numa orientação (vazio: o padrão). */
    fun edits(console: String, portrait: Boolean): Map<String, ControlEdit> =
        TouchEdits.decode(prefs.getString(layoutKey(console, portrait), null))

    fun saveEdits(console: String, portrait: Boolean, edits: Map<String, ControlEdit>) {
        val key = layoutKey(console, portrait)
        val text = TouchEdits.encode(edits)
        prefs.edit().apply { if (text == "{}") remove(key) else putString(key, text) }.apply()
    }

    private fun layoutKey(console: String, portrait: Boolean) = "layout.$console." + if (portrait) "portrait" else "landscape"

    /** A opacidade seguinte, voltando à primeira no fim. */
    fun nextOpacity(): Float = OPACITIES[(OPACITIES.indexOf(opacity) + 1) % OPACITIES.size]

    companion object {
        val OPACITIES = listOf(0.25f, 0.5f, 0.75f, 1f)
    }
}
