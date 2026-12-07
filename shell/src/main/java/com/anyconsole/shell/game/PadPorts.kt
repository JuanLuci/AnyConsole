package com.anyconsole.shell.game

import com.anyconsole.core.ICore
import com.anyconsole.core.InputChannel

/**
 * Controles físicos e jogadores: cada controle fica com uma porta (jogador
 * 1 a 4) na ordem em que aperta o primeiro botão, e guarda o próprio estado.
 * Teclado e o que não é controle caem no jogador 1.
 */
class PadPorts {

    /** O que um controle está apertando. */
    class Pad {
        var buttons = 0
        /** Direcional vindo de eixo (HAT ou analógico esquerdo), somado a [buttons]. */
        var axisDpad = 0
        var lx = 0f
        var ly = 0f
        var rx = 0f
        var ry = 0f
        var l2 = 0f
        var r2 = 0f

        fun clear() {
            buttons = 0
            axisDpad = 0
            lx = 0f; ly = 0f; rx = 0f; ry = 0f; l2 = 0f; r2 = 0f
        }
    }

    private val ports = LinkedHashMap<Int, Int>()
    private val pads = Array(InputChannel.PORTS) { Pad() }

    /** Porta do controle [deviceId]; um controle novo fica com a primeira livre. null: todas ocupadas. */
    fun portOf(deviceId: Int): Int? {
        ports[deviceId]?.let { return it }
        val free = (0 until InputChannel.PORTS).firstOrNull { it !in ports.values } ?: return null
        ports[deviceId] = free
        return free
    }

    /** Porta sem atribuir (pra saber de quem é a vibração, por exemplo). */
    fun assigned(deviceId: Int): Int? = ports[deviceId]

    /** O controle que está na porta, se algum. */
    fun deviceAt(port: Int): Int? = ports.entries.firstOrNull { it.value == port }?.key

    /** Controles e portas, na ordem dos jogadores. */
    fun players(): List<Pair<Int, Int>> = ports.entries.map { it.key to it.value }.sortedBy { it.second }

    /** Controle desconectado: a porta dele fica livre. */
    fun forget(deviceId: Int) {
        ports.remove(deviceId)?.let { pads[it].clear() }
    }

    /** Recomeça a ordem: o próximo controle a apertar algo vira o jogador 1. */
    fun reset() {
        ports.clear()
        pads.forEach(Pad::clear)
    }

    fun pad(port: Int): Pad = pads[port]

    /** Solta tudo (menu aberto, app no fundo). */
    fun releaseAll() = pads.forEach(Pad::clear)
}

/** Atalhos do controle: com Select apertado, outro botão faz uma ação em vez de ir pro jogo. */
enum class Hotkey {
    /** Acelerar enquanto segura. */
    FAST_FORWARD,

    /** Voltar no tempo enquanto segura. */
    REWIND,
    QUICK_SAVE,
    QUICK_LOAD,
    MENU,
    ;

    /** Vale enquanto o botão está apertado (soltar desfaz). */
    val hold: Boolean get() = this == FAST_FORWARD || this == REWIND

    companion object {
        /** O botão que, com Select, dispara o atalho. */
        val BUTTON: Int = ICore.BUTTON_SELECT

        /** Que atalho [bit] dispara com [BUTTON] apertado. */
        fun of(bit: Int): Hotkey? = when (bit) {
            ICore.BUTTON_R1 -> FAST_FORWARD
            ICore.BUTTON_L1 -> REWIND
            ICore.BUTTON_R2 -> QUICK_SAVE
            ICore.BUTTON_L2 -> QUICK_LOAD
            ICore.BUTTON_START -> MENU
            else -> null
        }
    }
}
