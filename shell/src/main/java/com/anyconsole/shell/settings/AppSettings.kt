package com.anyconsole.shell.settings

import android.content.Context
import android.content.SharedPreferences
import com.anyconsole.core.ICore

/** Como a imagem ocupa a tela; [value] é o de `anyconsole.scale`. */
enum class ImageScale(val value: String) {
    FIT("fit"),
    INTEGER("integer"),
    STRETCH("stretch"),
    ;

    fun next(): ImageScale = entries[(ordinal + 1) % entries.size]

    companion object {
        fun of(value: String?): ImageScale? = entries.firstOrNull { it.value == value }
    }
}

/** Imagem e som de um jogo: o que vai pro core antes do loadGame. */
data class GameView(val scale: ImageScale = ImageScale.FIT, val sharp: Boolean = false, val sound: Boolean = true) {
    /** As opções do contrato que isto vira. */
    fun options(): Map<String, String> = mapOf(
        ICore.OPTION_SCALE to scale.value,
        ICore.OPTION_FILTER to if (sharp) "sharp" else "smooth",
        ICore.OPTION_AUDIO to if (sound) "on" else "off",
    )
}

/** O que um jogo muda em relação ao padrão; null é "como no padrão". */
data class GameOverrides(val scale: ImageScale? = null, val sharp: Boolean? = null, val sound: Boolean? = null) {
    val isEmpty: Boolean get() = scale == null && sharp == null && sound == null

    fun over(base: GameView) = GameView(scale ?: base.scale, sharp ?: base.sharp, sound ?: base.sound)
}

/**
 * Opções do app: imagem e som pra todos os jogos, o que cada jogo muda por
 * cima ([GameOverrides], chave = id do jogo, o endereço da ROM), e o
 * comportamento do controle na tela. Valores das opções de core ficam no
 * [com.anyconsole.shell.game.CoreOptionStore].
 */
class AppSettings(private val prefs: SharedPreferences) {

    constructor(context: Context) : this(context.getSharedPreferences("settings", Context.MODE_PRIVATE))

    /** Imagem e som de todos os jogos. */
    var view: GameView
        get() = GameView(
            ImageScale.of(prefs.getString("scale", null)) ?: ImageScale.FIT,
            prefs.getBoolean("sharp", false),
            prefs.getBoolean("sound", true),
        )
        set(v) = prefs.edit().putString("scale", v.scale.value).putBoolean("sharp", v.sharp).putBoolean("sound", v.sound).apply()

    /** Esconder o controle na tela quando um controle físico é usado. */
    var autoHideTouch: Boolean
        get() = prefs.getBoolean("autohide_touch", true)
        set(v) = prefs.edit().putBoolean("autohide_touch", v).apply()

    /** Contador de FPS e velocidade no canto da tela de jogo. */
    var showFps: Boolean
        get() = prefs.getBoolean("show_fps", false)
        set(v) = prefs.edit().putBoolean("show_fps", v).apply()

    fun overrides(game: String): GameOverrides = GameOverrides(
        ImageScale.of(prefs.getString(gameKey(game, "scale"), null)),
        prefs.getString(gameKey(game, "sharp"), null)?.toBooleanStrictOrNull(),
        prefs.getString(gameKey(game, "sound"), null)?.toBooleanStrictOrNull(),
    )

    fun setOverrides(game: String, o: GameOverrides) {
        prefs.edit().apply {
            putOrRemove(gameKey(game, "scale"), o.scale?.value)
            putOrRemove(gameKey(game, "sharp"), o.sharp?.toString())
            putOrRemove(gameKey(game, "sound"), o.sound?.toString())
        }.apply()
    }

    /** O que vale pro jogo: o padrão com o que ele muda por cima. */
    fun viewFor(game: String): GameView = overrides(game).over(view)

    fun clearOverrides(game: String) = setOverrides(game, GameOverrides())

    /** Jogos que mudam alguma coisa de imagem ou som. */
    fun gamesWithOverrides(): Set<String> =
        prefs.all.keys.filter { it.startsWith(GAME_PREFIX) }.map { it.removePrefix(GAME_PREFIX).substringBeforeLast('\n') }.toSet()

    private fun SharedPreferences.Editor.putOrRemove(key: String, value: String?) {
        if (value == null) remove(key) else putString(key, value)
    }

    companion object {
        private const val GAME_PREFIX = "game\n"

        private fun gameKey(game: String, field: String) = "$GAME_PREFIX$game\n$field"
    }
}
