package com.anyconsole.shell.touch

import android.content.Context
import android.content.SharedPreferences
import org.json.JSONArray
import org.json.JSONObject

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

    /** Tamanho de todo o controle, um de [SIZES]. */
    var size: Float
        get() = prefs.getFloat("size", 1f).let { s -> SIZES.minBy { kotlin.math.abs(it - s) } }
        set(value) = prefs.edit().putFloat("size", value).apply()

    fun nextSize(): Float = SIZES[(SIZES.indexOf(size) + 1) % SIZES.size]

    /** O controle some quando ninguém toca nele (continua funcionando; volta ao tocar). */
    var fade: Boolean
        get() = prefs.getBoolean("fade", false)
        set(value) = prefs.edit().putBoolean("fade", value).apply()

    /**
     * Layout editado de um console numa orientação (vazio: o padrão). Com
     * [game] que tem layout próprio ([ownLayout]), o do jogo.
     */
    fun edits(console: String, portrait: Boolean, game: String? = null): Map<String, ControlEdit> =
        TouchEdits.decode(prefs.getString(layoutKey(console, portrait, game), null))

    fun saveEdits(console: String, portrait: Boolean, edits: Map<String, ControlEdit>, game: String? = null) {
        val key = layoutKey(console, portrait, game)
        val text = TouchEdits.encode(edits)
        prefs.edit().apply { if (text == "{}") remove(key) else putString(key, text) }.apply()
    }

    /** O jogo tem layout só dele (senão usa o do console). */
    fun ownLayout(game: String): Boolean = prefs.getBoolean("own.$game", false)

    /** Liga: o jogo começa com uma cópia do layout do console. Desliga: volta pro do console. */
    fun setOwnLayout(console: String, game: String, on: Boolean) {
        val e = prefs.edit()
        for (portrait in listOf(true, false)) {
            val key = gameLayoutKey(game, portrait)
            if (on) {
                prefs.getString(layoutKey(console, portrait), null)?.let { e.putString(key, it) } ?: e.remove(key)
            } else {
                e.remove(key)
            }
        }
        if (on) e.putBoolean("own.$game", true) else e.remove("own.$game")
        e.apply()
    }

    /** Botões combinados de um console: os bits do ICore que cada um aperta. */
    fun extras(console: String): List<Int> =
        prefs.getString("extras.$console", null)?.split(',')?.mapNotNull { it.toIntOrNull()?.takeIf { b -> b != 0 } }.orEmpty()

    fun saveExtras(console: String, extras: List<Int>) {
        prefs.edit().apply {
            if (extras.isEmpty()) remove("extras.$console") else putString("extras.$console", extras.joinToString(","))
        }.apply()
    }

    /** O controle de um console (layout das duas orientações, modos e combinados) num JSON pra guardar ou passar. */
    fun export(console: String, game: String? = null): String = JSONObject()
        .put(EXPORT_TAG, 1)
        .put("console", console)
        .put("portrait", JSONObject(TouchEdits.encode(edits(console, true, game))))
        .put("landscape", JSONObject(TouchEdits.encode(edits(console, false, game))))
        .put("modes", JSONObject(TouchEdits.encodeModes(modes(console))))
        .put("extras", JSONArray(extras(console)))
        .toString(2)

    /** Lê um [export] pro console [console] (e pro jogo, se ele tem layout próprio). false: não é um arquivo nosso. */
    fun import(console: String, text: String, game: String? = null): Boolean = runCatching {
        val o = JSONObject(text)
        if (!o.has(EXPORT_TAG)) return false
        saveEdits(console, true, TouchEdits.decode(o.optJSONObject("portrait")?.toString()), game)
        saveEdits(console, false, TouchEdits.decode(o.optJSONObject("landscape")?.toString()), game)
        saveModes(console, TouchEdits.decodeModes(o.optJSONObject("modes")?.toString()))
        val list = o.optJSONArray("extras")
        saveExtras(console, (0 until (list?.length() ?: 0)).map { list!!.optInt(it) }.filter { it != 0 })
        true
    }.getOrDefault(false)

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
            verticalRatio = prefs.getFloat("look_vratio", 1f),
            curve = prefs.getFloat("look_curve", 1f),
            tilt = prefs.getBoolean("tilt", false),
        )
        set(v) = prefs.edit()
            .putBoolean("look", v.look)
            .putBoolean("left_anywhere", v.leftAnywhere)
            .putFloat("look_sens", v.sensitivity)
            .putBoolean("invert_y", v.invertY)
            .putFloat("anti_deadzone", v.antiDeadzone)
            .putBoolean("gyro", v.gyro)
            .putFloat("gyro_sens", v.gyroSensitivity)
            .putFloat("look_vratio", v.verticalRatio)
            .putFloat("look_curve", v.curve)
            .putBoolean("tilt", v.tilt)
            .apply()

    private fun layoutKey(console: String, portrait: Boolean, game: String? = null) =
        if (game != null && ownLayout(game)) gameLayoutKey(game, portrait) else "layout.$console." + orientation(portrait)

    private fun gameLayoutKey(game: String, portrait: Boolean) = "layout.game.$game." + orientation(portrait)

    private fun orientation(portrait: Boolean) = if (portrait) "portrait" else "landscape"

    /** A opacidade seguinte, voltando à primeira no fim. */
    fun nextOpacity(): Float = OPACITIES[(OPACITIES.indexOf(opacity) + 1) % OPACITIES.size]

    companion object {
        val OPACITIES = listOf(0.25f, 0.5f, 0.75f, 1f)
        val SIZES = listOf(0.8f, 0.9f, 1f, 1.1f, 1.25f)
        private const val EXPORT_TAG = "anyconsole_touch"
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
    /** A mira vertical vezes isto, em [VERTICAL]. */
    val verticalRatio: Float = 1f,
    /** Curva da mira, em [CURVES] ([AimCurve]). */
    val curve: Float = 1f,
    /** Inclinar o aparelho (como um volante) move o analógico esquerdo. */
    val tilt: Boolean = false,
) {
    fun nextSensitivity() = copy(sensitivity = next(SENSITIVITIES, sensitivity))
    fun nextVertical() = copy(verticalRatio = next(VERTICAL, verticalRatio))
    fun nextCurve() = copy(curve = next(CURVES, curve))
    fun nextGyroSensitivity() = copy(gyroSensitivity = next(SENSITIVITIES, gyroSensitivity))
    fun nextDeadzone() = copy(antiDeadzone = next(DEADZONES, antiDeadzone))

    fun config(dp: Float, modes: Map<String, ControlMode>) =
        TouchTracker.Config(
            dp = dp,
            look = look,
            lookSensitivity = sensitivity,
            antiDeadzone = antiDeadzone,
            verticalRatio = verticalRatio,
            curve = curve,
            invertY = invertY,
            leftAnywhere = leftAnywhere,
            modes = modes,
        )

    companion object {
        val SENSITIVITIES = listOf(0.25f, 0.5f, 0.75f, 1f, 1.5f, 2f, 3f)
        val DEADZONES = listOf(0f, 0.1f, 0.15f, 0.2f, 0.25f, 0.3f)
        val VERTICAL = listOf(0.5f, 0.75f, 1f, 1.25f, 1.5f)
        /** Reta, suave, forte. */
        val CURVES = listOf(1f, 1.5f, 2.2f)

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
