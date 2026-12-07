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

    /** Turbo, travar, mirar e esconder por controle de um console ([ControlMode]). */
    fun modes(console: String): Map<String, ControlMode> = TouchEdits.decodeModes(prefs.getString("modes.$console", null))

    fun saveModes(console: String, modes: Map<String, ControlMode>) {
        val text = TouchEdits.encodeModes(modes)
        prefs.edit().apply { if (text == "{}") remove("modes.$console") else putString("modes.$console", text) }.apply()
    }

    /** Tocar na área livre aponta (Wii, pistola), por console. */
    fun pointer(console: String): Boolean = prefs.getBoolean("pointer.$console", false)

    fun setPointer(console: String, on: Boolean) {
        prefs.edit().apply { if (on) putBoolean("pointer.$console", true) else remove("pointer.$console") }.apply()
    }

    /** Mira e analógicos do controle da tela, e o giroscópio. */
    var aim: AimPrefs
        get() = AimPrefs(
            look = prefs.getBoolean("look", true),
            leftAnywhere = prefs.getBoolean("left_anywhere", true),
            sensitivity = prefs.getFloat("look_sens", 1f),
            invertY = prefs.getBoolean("invert_y", false),
            antiDeadzone = prefs.getFloat("anti_deadzone", 0.15f),
            gyro = prefs.getBoolean("gyro", false),
            gyroSensitivity = prefs.getFloat("gyro_sens", 1f),
        )
        set(v) = prefs.edit()
            .putBoolean("look", v.look)
            .putBoolean("left_anywhere", v.leftAnywhere)
            .putFloat("look_sens", v.sensitivity)
            .putBoolean("invert_y", v.invertY)
            .putFloat("anti_deadzone", v.antiDeadzone)
            .putBoolean("gyro", v.gyro)
            .putFloat("gyro_sens", v.gyroSensitivity)
            .apply()

    private fun layoutKey(console: String, portrait: Boolean) = "layout.$console." + if (portrait) "portrait" else "landscape"

    /** A opacidade seguinte, voltando à primeira no fim. */
    fun nextOpacity(): Float = OPACITIES[(OPACITIES.indexOf(opacity) + 1) % OPACITIES.size]

    companion object {
        val OPACITIES = listOf(0.25f, 0.5f, 0.75f, 1f)
    }
}

/**
 * Mira pelo controle da tela e pelo giroscópio (ver [TouchTracker.Config]).
 * As sensibilidades e a compensação andam por [SENSITIVITIES] e [DEADZONES].
 */
data class AimPrefs(
    /** Arrastar a área livre da metade direita mira. */
    val look: Boolean = true,
    /** A área livre da metade esquerda vira o analógico esquerdo. */
    val leftAnywhere: Boolean = true,
    val sensitivity: Float = 1f,
    val invertY: Boolean = false,
    val antiDeadzone: Float = 0.15f,
    val gyro: Boolean = false,
    /** 1: girar o aparelho a 1 rad/s (~57°/s) é o analógico no fim. */
    val gyroSensitivity: Float = 1f,
) {
    fun nextSensitivity() = copy(sensitivity = next(SENSITIVITIES, sensitivity))
    fun nextGyroSensitivity() = copy(gyroSensitivity = next(SENSITIVITIES, gyroSensitivity))
    fun nextDeadzone() = copy(antiDeadzone = next(DEADZONES, antiDeadzone))

    fun config(dp: Float, modes: Map<String, ControlMode>) =
        TouchTracker.Config(dp, look, sensitivity, antiDeadzone, invertY, leftAnywhere, modes)

    companion object {
        val SENSITIVITIES = listOf(0.25f, 0.5f, 0.75f, 1f, 1.5f, 2f, 3f)
        val DEADZONES = listOf(0f, 0.1f, 0.15f, 0.2f, 0.25f, 0.3f)

        /** O valor depois do mais perto de [v], voltando ao primeiro. */
        fun next(list: List<Float>, v: Float): Float {
            val i = list.indices.minBy { kotlin.math.abs(list[it] - v) }
            return list[(i + 1) % list.size]
        }

        /** "×1,5", "15%". */
        fun sensitivityLabel(v: Float) = "×" + (if (v == v.toInt().toFloat()) v.toInt().toString() else v.toString().replace('.', ','))
        fun percentLabel(v: Float) = "${kotlin.math.round(v * 100).toInt()}%"
    }
}
