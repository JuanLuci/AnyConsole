package com.anyconsole.shell.game

import android.content.Context
import android.content.SharedPreferences
import android.view.KeyEvent
import com.anyconsole.core.ICore

/**
 * Qual tecla do controle físico (ou teclado) aperta qual botão do [ICore].
 * Uma tecla por botão. O mapa pode valer pra todos os jogos, só pro console
 * ou só pro jogo; vale o mais específico que existir.
 */
class PadMapping(
    private val prefs: SharedPreferences,
    private val console: String? = null,
    private val game: String? = null,
) {

    constructor(context: Context, console: String? = null, game: String? = null) :
        this(context.getSharedPreferences("pad", Context.MODE_PRIVATE), console, game)

    /** Onde vale uma troca de botão. */
    enum class Scope { ALL, CONSOLE, GAME }

    /** keyCode -> bit do [ICore], o que vale neste jogo. */
    fun map(): Map<Int, Int> = map(scope())

    /** O mapa visto de [scope]: o dele, ou o do nível de cima se ele não tem. */
    fun map(scope: Scope): Map<Int, Int> =
        Scope.entries.filter { it <= scope }.reversed().firstNotNullOfOrNull { stored(it) } ?: DEFAULT

    /** O nível mais específico que tem mapa próprio (onde o editor abre). */
    fun scope(): Scope = Scope.entries.reversed().firstOrNull { stored(it) != null } ?: Scope.ALL

    /** Os níveis que dá pra editar (sem console ou jogo conhecidos, só o geral). */
    fun scopes(): List<Scope> = Scope.entries.filter { key(it) != null }

    fun assign(scope: Scope, bit: Int, keyCode: Int) = save(scope, assigned(map(scope), bit, keyCode))

    fun assign(bit: Int, keyCode: Int) = assign(Scope.ALL, bit, keyCode)

    /** Apaga o mapa de [scope]: volta a valer o de cima (no geral, o padrão). */
    fun reset(scope: Scope = Scope.ALL) {
        val k = key(scope) ?: return
        prefs.edit().remove(k).apply()
    }

    private fun stored(scope: Scope): Map<Int, Int>? = key(scope)?.let { decode(prefs.getString(it, null)) }

    private fun save(scope: Scope, map: Map<Int, Int>) {
        val k = key(scope) ?: return
        prefs.edit().putString(k, encode(map)).apply()
    }

    private fun key(scope: Scope): String? = when (scope) {
        Scope.ALL -> KEY
        Scope.CONSOLE -> console?.let { "$KEY.console.$it" }
        Scope.GAME -> game?.let { "$KEY.game.$it" }
    }

    companion object {
        private const val KEY = "map"

        val DEFAULT: Map<Int, Int> = mapOf(
            KeyEvent.KEYCODE_DPAD_UP to ICore.BUTTON_UP,
            KeyEvent.KEYCODE_DPAD_DOWN to ICore.BUTTON_DOWN,
            KeyEvent.KEYCODE_DPAD_LEFT to ICore.BUTTON_LEFT,
            KeyEvent.KEYCODE_DPAD_RIGHT to ICore.BUTTON_RIGHT,
            KeyEvent.KEYCODE_BUTTON_A to ICore.BUTTON_A,
            KeyEvent.KEYCODE_BUTTON_B to ICore.BUTTON_B,
            KeyEvent.KEYCODE_BUTTON_X to ICore.BUTTON_X,
            KeyEvent.KEYCODE_BUTTON_Y to ICore.BUTTON_Y,
            KeyEvent.KEYCODE_BUTTON_L1 to ICore.BUTTON_L1,
            KeyEvent.KEYCODE_BUTTON_R1 to ICore.BUTTON_R1,
            KeyEvent.KEYCODE_BUTTON_L2 to ICore.BUTTON_L2,
            KeyEvent.KEYCODE_BUTTON_R2 to ICore.BUTTON_R2,
            KeyEvent.KEYCODE_BUTTON_THUMBL to ICore.BUTTON_L3,
            KeyEvent.KEYCODE_BUTTON_THUMBR to ICore.BUTTON_R3,
            KeyEvent.KEYCODE_BUTTON_START to ICore.BUTTON_START,
            KeyEvent.KEYCODE_BUTTON_SELECT to ICore.BUTTON_SELECT,
        )

        /** Os botões do editor, na ordem da tela. */
        val BUTTONS = listOf(
            ICore.BUTTON_A, ICore.BUTTON_B, ICore.BUTTON_X, ICore.BUTTON_Y,
            ICore.BUTTON_L1, ICore.BUTTON_R1, ICore.BUTTON_L2, ICore.BUTTON_R2,
            ICore.BUTTON_L3, ICore.BUTTON_R3, ICore.BUTTON_START, ICore.BUTTON_SELECT,
            ICore.BUTTON_UP, ICore.BUTTON_DOWN, ICore.BUTTON_LEFT, ICore.BUTTON_RIGHT,
        )

        /** Teclas do sistema ou do menu: nunca viram botão do jogo. */
        fun reserved(keyCode: Int) = keyCode in setOf(
            KeyEvent.KEYCODE_BACK, KeyEvent.KEYCODE_HOME, KeyEvent.KEYCODE_BUTTON_MODE,
            KeyEvent.KEYCODE_VOLUME_UP, KeyEvent.KEYCODE_VOLUME_DOWN, KeyEvent.KEYCODE_VOLUME_MUTE,
            KeyEvent.KEYCODE_POWER, KeyEvent.KEYCODE_APP_SWITCH, KeyEvent.KEYCODE_UNKNOWN,
        )

        /** [keyCode] passa a apertar [bit]: sai de onde estava, e o que apertava [bit] antes se solta. */
        fun assigned(map: Map<Int, Int>, bit: Int, keyCode: Int): Map<Int, Int> =
            map.filter { (k, b) -> k != keyCode && b != bit } + (keyCode to bit)

        /** "KEYCODE_BUTTON_L1" -> "L1", "KEYCODE_SPACE" -> "SPACE". */
        fun keyName(keyCode: Int, raw: String = KeyEvent.keyCodeToString(keyCode)): String =
            raw.removePrefix("KEYCODE_").removePrefix("BUTTON_")

        fun encode(map: Map<Int, Int>) = map.entries.joinToString(",") { "${it.key}:${it.value}" }

        fun decode(text: String?): Map<Int, Int>? {
            if (text == null) return null
            if (text.isEmpty()) return emptyMap()
            return text.split(',').mapNotNull { pair ->
                val (k, b) = pair.split(':').takeIf { it.size == 2 } ?: return@mapNotNull null
                val key = k.toIntOrNull() ?: return@mapNotNull null
                val bit = b.toIntOrNull()?.takeIf { it in BUTTONS } ?: return@mapNotNull null
                key to bit
            }.toMap()
        }
    }
}
