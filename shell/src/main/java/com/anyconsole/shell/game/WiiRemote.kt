package com.anyconsole.shell.game

import android.content.Context
import kotlin.math.hypot
import kotlin.math.sqrt

/**
 * How the Wii Remote is held, per game: the controller type Dolphin (libretro)
 * puts on every port ([device], sent as ICore.OPTION_DEVICE). Most Wii games
 * ask for the remote upright; party and platform games hold it sideways, where
 * the buttons and the tilt change meaning.
 */
enum class WiiRemote(val key: String, val device: Int) {
    UPRIGHT("upright", 1),
    SIDEWAYS("sideways", 513),
    NUNCHUK("nunchuk", 769),
    CLASSIC("classic", 1025);

    /** Dolphin only takes the motion sensors for the bare remote (not with the Nunchuk or Classic Controller). */
    val takesMotion: Boolean get() = this == UPRIGHT || this == SIDEWAYS

    fun next(): WiiRemote = entries[(ordinal + 1) % entries.size]

    companion object {
        fun fromKey(key: String?): WiiRemote? = entries.firstOrNull { it.key == key }

        /**
         * Games played with the remote sideways, by the first three letters of
         * the disc id (the fourth is the region): Mario Party 8 and 9, New
         * Super Mario Bros. Wii, Kirby's Return to Dream Land, Mario Kart Wii.
         */
        private val SIDEWAYS_GAMES = setOf("RM8", "SSQ", "SMN", "SUK", "RMC")

        fun defaultFor(discId: String?): WiiRemote =
            if (discId != null && discId.take(3) in SIDEWAYS_GAMES) SIDEWAYS else UPRIGHT

        /** Bytes [discId] needs from the start of the file. */
        const val HEAD_SIZE = 0x260

        /**
         * The game's 6-character id (e.g. "RM8E01") from the start of a Wii or
         * GameCube image: a plain disc (ISO, GCM, NKit) has it first, WBFS at
         * 0x200, WIA and RVZ in their disc header copy at 0x58.
         */
        fun discId(head: ByteArray): String? {
            fun magic(text: String) = head.size >= 4 && (0 until 4).all { head[it] == text[it].code.toByte() }
            val at = when {
                magic("WBFS") -> 0x200
                magic("WIA\u0001") || magic("RVZ\u0001") -> 0x58
                else -> 0
            }
            if (head.size < at + 6) return null
            val id = String(head, at, 6, Charsets.US_ASCII)
            return id.takeIf { s -> s.all { it in 'A'..'Z' || it in '0'..'9' } }
        }
    }
}

/**
 * The Wii Remote's pointer moved by a stick like a mouse: the stick sets the
 * speed, and the pointer stays where it was left (Dolphin's own stick pointer
 * is absolute: let go and it jumps back to the middle). Positions are 0 to 1
 * across the screen, as the input channel's pointer.
 */
object WiiAim {
    const val DEADZONE = 0.15f
    /** Screen heights per second with the stick all the way... */
    private const val SPEED = 1.25f
    /** ...plus this much as soon as it leaves the dead zone, so a light push still creeps. */
    private const val CREEP = 0.125f

    fun moving(x: Float, y: Float) = hypot(x, y) > DEADZONE

    /**
     * [pos] after [dt] seconds with the stick at ([x], [y]), as the Starling
     * menu cursor: a round dead zone, the speed growing straight with the push
     * from a small floor, the same on both axes ([aspect] is width / height).
     */
    fun step(pos: FloatArray, x: Float, y: Float, dt: Float, aspect: Float = 16f / 9f) {
        val len = hypot(x, y)
        if (len <= DEADZONE || !len.isFinite()) return
        val push = ((len - DEADZONE) / (1f - DEADZONE)).coerceAtMost(1f)
        val step = (SPEED * push + CREEP) * dt / len
        pos[0] = (pos[0] + x * step / aspect.coerceAtLeast(0.1f)).coerceIn(0f, 1f)
        pos[1] = (pos[1] + y * step).coerceIn(0f, 1f)
    }

    /**
     * Upright, the remote's A is a thumb button and B the trigger underneath:
     * pointing with the right stick leaves no thumb for A, so R1 also presses
     * A and L1 also B (both unused by the upright remote).
     */
    fun buttons(bits: Int, remote: WiiRemote): Int {
        if (remote != WiiRemote.UPRIGHT) return bits
        var b = bits
        if (b and com.anyconsole.core.ICore.BUTTON_R1 != 0) b = b or com.anyconsole.core.ICore.BUTTON_A
        if (b and com.anyconsole.core.ICore.BUTTON_L1 != 0) b = b or com.anyconsole.core.ICore.BUTTON_B
        return b
    }
}

/** The remote picked for each game, and whether the phone's motion drives it. */
class WiiRemoteStore(context: Context) {
    private val prefs = context.getSharedPreferences("wii_remote", Context.MODE_PRIVATE)

    fun get(gameId: String, discId: String?): WiiRemote =
        WiiRemote.fromKey(prefs.getString(gameId, null)) ?: WiiRemote.defaultFor(discId)

    fun set(gameId: String, remote: WiiRemote) = prefs.edit().putString(gameId, remote.key).apply()

    /** The phone's accelerometer and gyroscope as the remote's (on by default). */
    var motion: Boolean
        get() = prefs.getBoolean(MOTION, true)
        set(value) = prefs.edit().putBoolean(MOTION, value).apply()

    private companion object {
        const val MOTION = "\u0000motion"
    }
}

/**
 * The phone's sensors as the Wii Remote's: axes, units and the pose the player
 * holds it in.
 *
 * Dolphin reads the remote's own axes (+x left, +y toward the player, +z out of
 * the buttons), accelerometer in g with +1 on z at rest, gyroscope in rad/s.
 * The phone comes in screen axes (x right, y up, z out of the screen):
 * - upright, the top of the screen points at the TV and the screen is the
 *   buttons' face;
 * - sideways, the screen's right edge is the remote's end with the 1 and 2
 *   buttons, as when holding it like a NES controller.
 *
 * No one plays with the phone lying flat, so the pose in the first moments
 * (the first [CALIBRATION] readings after the sensors start: game start and
 * every return from the menu) becomes the remote at rest. The phone held up
 * in front of the face then reads as the remote flat, and turning it like a
 * steering wheel is the remote's steering.
 *
 * The values go to Dolphin (libretro) as they are, sideways too: its sensor
 * reading turns x and y a quarter (UpdateAccelerometer, UpdateGyro) and the
 * sideways remote turns them back (Wiimote::GetOrientation), so the two cancel.
 * Turning them here as well put the steering on tilting forward and back.
 */
class WiiMotion {
    var sideways = false

    /** Latest values, on the remote's axes, calibrated. */
    val accel = floatArrayOf(0f, 0f, 1f)
    val gyro = FloatArray(3)

    private var rotation: FloatArray? = null
    private val sum = FloatArray(3)
    private var samples = 0

    /** Starts over: the next readings set the pose at rest. */
    fun reset() {
        rotation = null
        samples = 0
        sum.fill(0f)
        accel[0] = 0f; accel[1] = 0f; accel[2] = 1f
        gyro.fill(0f)
    }

    /** Accelerometer in m/s², screen axes. True when [accel] changed. */
    fun onAccel(x: Float, y: Float, z: Float): Boolean {
        val r = remote(x / GRAVITY, y / GRAVITY, z / GRAVITY)
        val rot = rotation ?: run {
            for (i in 0..2) sum[i] += r[i]
            if (++samples < CALIBRATION) return false
            rotationToUp(sum).also { rotation = it }
        }
        apply(rot, r, accel)
        return true
    }

    /** Gyroscope in rad/s, screen axes. True when [gyro] changed. */
    fun onGyro(x: Float, y: Float, z: Float): Boolean {
        val rot = rotation ?: return false
        apply(rot, remote(x, y, z), gyro)
        return true
    }

    private fun remote(x: Float, y: Float, z: Float): FloatArray =
        if (sideways) floatArrayOf(-y, x, z) else floatArrayOf(-x, -y, z)

    companion object {
        const val GRAVITY = 9.80665f
        const val CALIBRATION = 10

        private fun apply(m: FloatArray, v: FloatArray, out: FloatArray) {
            for (i in 0..2) out[i] = m[i * 3] * v[0] + m[i * 3 + 1] * v[1] + m[i * 3 + 2] * v[2]
        }

        /**
         * The smallest rotation (3x3, by rows) taking the direction of [g] to +z
         * (Rodrigues). Upside down it turns half a circle around x; no direction
         * (a zero reading) leaves things as they are.
         */
        fun rotationToUp(g: FloatArray): FloatArray {
            val len = sqrt(g[0] * g[0] + g[1] * g[1] + g[2] * g[2])
            if (len < 1e-3f) return floatArrayOf(1f, 0f, 0f, 0f, 1f, 0f, 0f, 0f, 1f)
            val x = g[0] / len
            val y = g[1] / len
            val c = g[2] / len
            if (c < -0.999f) return floatArrayOf(1f, 0f, 0f, 0f, -1f, 0f, 0f, 0f, -1f)
            // v = g × z = (y, -x, 0); R = I + [v]× + [v]×² / (1 + c).
            val k = 1f / (1f + c)
            return floatArrayOf(
                1f - x * x * k, -x * y * k, -x,
                -x * y * k, 1f - y * y * k, -y,
                x, y, 1f - (x * x + y * y) * k,
            )
        }
    }
}
