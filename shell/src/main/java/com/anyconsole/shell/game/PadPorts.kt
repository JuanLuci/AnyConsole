package com.anyconsole.shell.game

import com.anyconsole.core.ICore
import com.anyconsole.core.InputChannel

/**
 * Physical controllers and players: each controller gets a port (player
 * 1 to 4) in the order it presses its first button, and keeps its own state.
 * The keyboard and anything that isn't a controller fall to player 1.
 */
class PadPorts {

    /** What a controller is pressing. */
    class Pad {
        var buttons = 0
        /** D-pad coming from an axis (HAT or left stick), added to [buttons]. */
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

    /** Port of controller [deviceId]; a new controller takes the first free one. null: all taken. */
    fun portOf(deviceId: Int): Int? {
        ports[deviceId]?.let { return it }
        val free = (0 until InputChannel.PORTS).firstOrNull { it !in ports.values } ?: return null
        ports[deviceId] = free
        return free
    }

    /** Port without assigning (to know whose vibration it is, for example). */
    fun assigned(deviceId: Int): Int? = ports[deviceId]

    /** The controller in the port, if any. */
    fun deviceAt(port: Int): Int? = ports.entries.firstOrNull { it.value == port }?.key

    /** Controllers and ports, in player order. */
    fun players(): List<Pair<Int, Int>> = ports.entries.map { it.key to it.value }.sortedBy { it.second }

    /** Controller disconnected: its port becomes free. */
    fun forget(deviceId: Int) {
        ports.remove(deviceId)?.let { pads[it].clear() }
    }

    /** Restarts the order: the next controller to press something becomes player 1. */
    fun reset() {
        ports.clear()
        pads.forEach(Pad::clear)
    }

    fun pad(port: Int): Pad = pads[port]

    /** Releases everything (menu open, app in the background). */
    fun releaseAll() = pads.forEach(Pad::clear)
}

/** Controller hotkeys: with Select held, another button performs an action instead of going to the game. */
enum class Hotkey {
    /** Fast-forward while held. */
    FAST_FORWARD,

    /** Rewind while held. */
    REWIND,
    QUICK_SAVE,
    QUICK_LOAD,
    MENU,
    ;

    /** Active while the button is held (releasing undoes it). */
    val hold: Boolean get() = this == FAST_FORWARD || this == REWIND

    companion object {
        /** The button that, with Select, triggers the hotkey. */
        val BUTTON: Int = ICore.BUTTON_SELECT

        /** Which hotkey [bit] triggers with [BUTTON] held. */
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
