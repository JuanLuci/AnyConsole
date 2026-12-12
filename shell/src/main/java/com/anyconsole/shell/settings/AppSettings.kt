package com.anyconsole.shell.settings

import android.content.Context
import android.content.SharedPreferences
import com.anyconsole.core.ICore

/** How the image fills the screen; [value] is the `anyconsole.scale` one. */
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

/** Image aspect ratio; [value] is the `anyconsole.aspect` one. */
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

/** Where the image sits when there's spare vertical screen; [value] is the `anyconsole.align` one. */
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

/** Screen effect; [value] is the `anyconsole.effect` one. */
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

/** Maximum run-ahead, in frames. */
const val MAX_RUNAHEAD = 4

/** Zoom levels offered, in % (`anyconsole.zoom`). */
val ZOOMS = listOf(100, 110, 125, 150, 200)

fun nextZoom(zoom: Int): Int = ZOOMS[(ZOOMS.indexOf(zoom).coerceAtLeast(0) + 1) % ZOOMS.size]

/** A game's video and audio: what goes to the core before loadGame. */
data class GameView(
    val scale: ImageScale = ImageScale.FIT,
    val sharp: Boolean = false,
    val sound: Boolean = true,
    val aspect: ImageAspect = ImageAspect.CORE,
    val zoom: Int = 100,
    val align: ImageAlign = ImageAlign.CENTER,
    val effect: ImageEffect = ImageEffect.NONE,
) {
    /** The contract options this turns into. */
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

/** What a game changes relative to the default; null means "same as the default". */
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
 * App settings: video and audio for all games, what each game changes on
 * top ([GameOverrides], key = game id, the ROM's address), and the
 * on-screen controller's behavior. Core option values live in
 * [com.anyconsole.shell.game.CoreOptionStore].
 */
class AppSettings(private val prefs: SharedPreferences) {

    constructor(context: Context) : this(context.getSharedPreferences("settings", Context.MODE_PRIVATE))

    /** Video and audio for all games. */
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

    /** Hide the on-screen controller when a physical controller is used. */
    var autoHideTouch: Boolean
        get() = prefs.getBoolean("autohide_touch", true)
        set(v) = prefs.edit().putBoolean("autohide_touch", v).apply()

    /** Select + another physical controller button performs an action (see [com.anyconsole.shell.game.Hotkey]). */
    var hotkeys: Boolean
        get() = prefs.getBoolean("hotkeys", true)
        set(v) = prefs.edit().putBoolean("hotkeys", v).apply()

    /** Download missing covers from the libretro collection ([com.anyconsole.shell.library.Covers]). */
    var autoCovers: Boolean
        get() = prefs.getBoolean("auto_covers", false)
        set(v) = prefs.edit().putBoolean("auto_covers", v).apply()

    /** Folder (SAF tree) for the automatic save backup; null: off. */
    var backupFolder: String?
        get() = prefs.getString("backup_folder", null)
        set(v) = prefs.edit().apply { if (v == null) remove("backup_folder") else putString("backup_folder", v) }.apply()

    /** When the last automatic backup happened (ms). */
    var lastBackup: Long
        get() = prefs.getLong("last_backup", 0L)
        set(v) = prefs.edit().putLong("last_backup", v).apply()

    /** Save on exit and continue where you left off when opening the game. */
    var autoSave: Boolean
        get() = prefs.getBoolean("auto_save", true)
        set(v) = prefs.edit().putBoolean("auto_save", v).apply()

    /**
     * Automatic settings for this phone: core options from the device profile
     * (see com.anyconsole.shell.profile). Off sends only what the user chose.
     */
    var autoProfile: Boolean
        get() = prefs.getBoolean("auto_profile", true)
        set(v) = prefs.edit().putBoolean("auto_profile", v).apply()

    /** Sound in fast-forward too (pieces of it); off mutes it, as in RetroArch. */
    var fastAudio: Boolean
        get() = prefs.getBoolean("fast_audio", false)
        set(v) = prefs.edit().putBoolean("fast_audio", v).apply()

    /** Rewind buffer (uses memory and a bit of processing). */
    var rewind: Boolean
        get() = prefs.getBoolean("rewind", false)
        set(v) = prefs.edit().putBoolean("rewind", v).apply()

    /** Run-ahead frames (0 turns it off). */
    var runahead: Int
        get() = prefs.getInt("runahead", 0).coerceIn(0, MAX_RUNAHEAD)
        set(v) = prefs.edit().putInt("runahead", v.coerceIn(0, MAX_RUNAHEAD)).apply()

    /** Vibration the game asks for (on the physical controller in use or on the phone). */
    var rumble: Boolean
        get() = prefs.getBoolean("rumble", true)
        set(v) = prefs.edit().putBoolean("rumble", v).apply()

    /** FPS and speed counter in the corner of the game screen. */
    var showFps: Boolean
        get() = prefs.getBoolean("show_fps", false)
        set(v) = prefs.edit().putBoolean("show_fps", v).apply()

    /** The counter also shows frame time, temperature and battery charge. */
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

    /** What applies to the game: the default with what it changes on top. */
    fun viewFor(game: String): GameView = overrides(game).over(view)

    fun clearOverrides(game: String) = setOverrides(game, GameOverrides())

    /** Games that change something in video or audio. */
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
