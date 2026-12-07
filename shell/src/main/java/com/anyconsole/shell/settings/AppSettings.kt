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

/** Proporção da imagem; [value] é o de `anyconsole.aspect`. */
enum class ImageAspect(val value: String) {
    CORE("core"),
    R4_3("4:3"),
    R16_9("16:9"),
    SQUARE("square"),
    ;

    fun next(): ImageAspect = entries[(ordinal + 1) % entries.size]

    companion object {
        fun of(value: String?): ImageAspect? = entries.firstOrNull { it.value == value }
    }
}

/** Onde a imagem fica quando sobra tela na vertical; [value] é o de `anyconsole.align`. */
enum class ImageAlign(val value: String) {
    CENTER("center"),
    TOP("top"),
    BOTTOM("bottom"),
    ;

    fun next(): ImageAlign = entries[(ordinal + 1) % entries.size]

    companion object {
        fun of(value: String?): ImageAlign? = entries.firstOrNull { it.value == value }
    }
}

/** Efeito de tela; [value] é o de `anyconsole.effect`. */
enum class ImageEffect(val value: String) {
    NONE("none"),
    SCANLINES("scanlines"),
    LCD("lcd"),
    ;

    fun next(): ImageEffect = entries[(ordinal + 1) % entries.size]

    companion object {
        fun of(value: String?): ImageEffect? = entries.firstOrNull { it.value == value }
    }
}

/** Run-ahead máximo, em frames. */
const val MAX_RUNAHEAD = 4

/** Zooms oferecidos, em % (`anyconsole.zoom`). */
val ZOOMS = listOf(100, 110, 125, 150, 200)

fun nextZoom(zoom: Int): Int = ZOOMS[(ZOOMS.indexOf(zoom).coerceAtLeast(0) + 1) % ZOOMS.size]

/** Imagem e som de um jogo: o que vai pro core antes do loadGame. */
data class GameView(
    val scale: ImageScale = ImageScale.FIT,
    val sharp: Boolean = false,
    val sound: Boolean = true,
    val aspect: ImageAspect = ImageAspect.CORE,
    val zoom: Int = 100,
    val align: ImageAlign = ImageAlign.CENTER,
    val effect: ImageEffect = ImageEffect.NONE,
) {
    /** As opções do contrato que isto vira. */
    fun options(): Map<String, String> = mapOf(
        ICore.OPTION_SCALE to scale.value,
        ICore.OPTION_FILTER to if (sharp) "sharp" else "smooth",
        ICore.OPTION_AUDIO to if (sound) "on" else "off",
        ICore.OPTION_ASPECT to aspect.value,
        ICore.OPTION_ZOOM to zoom.toString(),
        ICore.OPTION_ALIGN to align.value,
        ICore.OPTION_EFFECT to effect.value,
    )
}

/** O que um jogo muda em relação ao padrão; null é "como no padrão". */
data class GameOverrides(
    val scale: ImageScale? = null,
    val sharp: Boolean? = null,
    val sound: Boolean? = null,
    val aspect: ImageAspect? = null,
    val zoom: Int? = null,
    val align: ImageAlign? = null,
    val effect: ImageEffect? = null,
) {
    val isEmpty: Boolean get() = this == GameOverrides()

    fun over(base: GameView) = GameView(
        scale ?: base.scale,
        sharp ?: base.sharp,
        sound ?: base.sound,
        aspect ?: base.aspect,
        zoom ?: base.zoom,
        align ?: base.align,
        effect ?: base.effect,
    )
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
            ImageAspect.of(prefs.getString("aspect", null)) ?: ImageAspect.CORE,
            prefs.getInt("zoom", 100),
            ImageAlign.of(prefs.getString("align", null)) ?: ImageAlign.CENTER,
            ImageEffect.of(prefs.getString("effect", null)) ?: ImageEffect.NONE,
        )
        set(v) = prefs.edit()
            .putString("scale", v.scale.value)
            .putBoolean("sharp", v.sharp)
            .putBoolean("sound", v.sound)
            .putString("aspect", v.aspect.value)
            .putInt("zoom", v.zoom)
            .putString("align", v.align.value)
            .putString("effect", v.effect.value)
            .apply()

    /** Esconder o controle na tela quando um controle físico é usado. */
    var autoHideTouch: Boolean
        get() = prefs.getBoolean("autohide_touch", true)
        set(v) = prefs.edit().putBoolean("autohide_touch", v).apply()

    /** Select + outro botão do controle físico faz uma ação (ver [com.anyconsole.shell.game.Hotkey]). */
    var hotkeys: Boolean
        get() = prefs.getBoolean("hotkeys", true)
        set(v) = prefs.edit().putBoolean("hotkeys", v).apply()

    /** Baixar capas que faltam do acervo do libretro ([com.anyconsole.shell.library.Covers]). */
    var autoCovers: Boolean
        get() = prefs.getBoolean("auto_covers", false)
        set(v) = prefs.edit().putBoolean("auto_covers", v).apply()

    /** Pasta (árvore do SAF) do backup automático dos saves; null: desligado. */
    var backupFolder: String?
        get() = prefs.getString("backup_folder", null)
        set(v) = prefs.edit().apply { if (v == null) remove("backup_folder") else putString("backup_folder", v) }.apply()

    /** Quando foi o último backup automático (ms). */
    var lastBackup: Long
        get() = prefs.getLong("last_backup", 0L)
        set(v) = prefs.edit().putLong("last_backup", v).apply()

    /** Salvar ao sair e continuar de onde parou ao abrir o jogo. */
    var autoSave: Boolean
        get() = prefs.getBoolean("auto_save", true)
        set(v) = prefs.edit().putBoolean("auto_save", v).apply()

    /** Fita de voltar no tempo (usa memória e um pouco de processamento). */
    var rewind: Boolean
        get() = prefs.getBoolean("rewind", false)
        set(v) = prefs.edit().putBoolean("rewind", v).apply()

    /** Frames de run-ahead (0 desliga). */
    var runahead: Int
        get() = prefs.getInt("runahead", 0).coerceIn(0, MAX_RUNAHEAD)
        set(v) = prefs.edit().putInt("runahead", v.coerceIn(0, MAX_RUNAHEAD)).apply()

    /** Vibração que o jogo pede (no controle físico em uso ou no celular). */
    var rumble: Boolean
        get() = prefs.getBoolean("rumble", true)
        set(v) = prefs.edit().putBoolean("rumble", v).apply()

    /** Contador de FPS e velocidade no canto da tela de jogo. */
    var showFps: Boolean
        get() = prefs.getBoolean("show_fps", false)
        set(v) = prefs.edit().putBoolean("show_fps", v).apply()

    /** O contador também mostra tempo de frame, temperatura e carga da bateria. */
    var fpsDetail: Boolean
        get() = prefs.getBoolean("fps_detail", false)
        set(v) = prefs.edit().putBoolean("fps_detail", v).apply()

    fun overrides(game: String): GameOverrides = GameOverrides(
        ImageScale.of(prefs.getString(gameKey(game, "scale"), null)),
        prefs.getString(gameKey(game, "sharp"), null)?.toBooleanStrictOrNull(),
        prefs.getString(gameKey(game, "sound"), null)?.toBooleanStrictOrNull(),
        ImageAspect.of(prefs.getString(gameKey(game, "aspect"), null)),
        prefs.getString(gameKey(game, "zoom"), null)?.toIntOrNull(),
        ImageAlign.of(prefs.getString(gameKey(game, "align"), null)),
        ImageEffect.of(prefs.getString(gameKey(game, "effect"), null)),
    )

    fun setOverrides(game: String, o: GameOverrides) {
        prefs.edit().apply {
            putOrRemove(gameKey(game, "scale"), o.scale?.value)
            putOrRemove(gameKey(game, "sharp"), o.sharp?.toString())
            putOrRemove(gameKey(game, "sound"), o.sound?.toString())
            putOrRemove(gameKey(game, "aspect"), o.aspect?.value)
            putOrRemove(gameKey(game, "zoom"), o.zoom?.toString())
            putOrRemove(gameKey(game, "align"), o.align?.value)
            putOrRemove(gameKey(game, "effect"), o.effect?.value)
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
