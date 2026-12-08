package com.anyconsole.shell.touch

import org.json.JSONObject

/**
 * What the user changed on an on-screen control: offset (fraction of width
 * and height, so it works on another screen of the same shape) and size.
 */
data class ControlEdit(val dx: Float = 0f, val dy: Float = 0f, val scale: Float = 1f)

/**
 * How an on-screen control behaves, chosen while editing. Applies to the console in
 * both orientations ([TouchSettings.modes]).
 * - [turbo]: presses and releases by itself while the finger is on the button;
 * - [toggle]: one tap presses, another releases (hold aim without a finger);
 * - [aim]: the pressing finger also aims when dragging (shoot and aim together);
 * - [hidden]: disappears from the screen (shown dimmed while editing, to bring it back).
 */
data class ControlMode(
    val turbo: Boolean = false,
    val toggle: Boolean = false,
    val aim: Boolean = false,
    val hidden: Boolean = false,
)

/** Edited layout: changes per control, per console and orientation ([TouchSettings]). */
object TouchEdits {

    const val MIN_SCALE = 0.5f
    const val MAX_SCALE = 2f

    /** Stable identity of a control within a console's layout. */
    fun key(c: TouchLayout.Control): String = "${c.kind}:${c.label}:${c.bits}:${c.stick}"

    /** The menu doesn't change: it's the way out of editing. */
    fun editable(c: TouchLayout.Control) = c.kind != TouchLayout.Kind.MENU

    /** The default layout with the changes; the center never leaves the screen. */
    fun apply(controls: List<TouchLayout.Control>, edits: Map<String, ControlEdit>, w: Float, h: Float) =
        controls.map { c ->
            val e = edits[key(c)]?.takeIf { editable(c) } ?: return@map c
            val s = e.scale.coerceIn(MIN_SCALE, MAX_SCALE)
            c.copy(
                cx = (c.cx + e.dx * w).coerceIn(0f, w),
                cy = (c.cy + e.dy * h).coerceIn(0f, h),
                r = c.r * s,
                halfH = c.halfH * s,
            )
        }

    fun encode(edits: Map<String, ControlEdit>): String = JSONObject().apply {
        for ((k, e) in edits) {
            if (e == ControlEdit()) continue
            put(k, JSONObject().put("dx", e.dx.toDouble()).put("dy", e.dy.toDouble()).put("s", e.scale.toDouble()))
        }
    }.toString()

    /** Turbo, lock and aim are for buttons only; hide, for everything that can be edited. */
    fun hasButtonModes(c: TouchLayout.Control) =
        (c.kind == TouchLayout.Kind.ROUND || c.kind == TouchLayout.Kind.PILL) && c.bits != 0

    fun encodeModes(modes: Map<String, ControlMode>): String = JSONObject().apply {
        for ((k, m) in modes) {
            if (m == ControlMode()) continue
            put(k, JSONObject().put("turbo", m.turbo).put("toggle", m.toggle).put("aim", m.aim).put("hidden", m.hidden))
        }
    }.toString()

    fun decodeModes(text: String?): Map<String, ControlMode> = runCatching {
        val o = JSONObject(text ?: return emptyMap())
        o.keys().asSequence().mapNotNull { k ->
            val m = o.optJSONObject(k) ?: return@mapNotNull null
            k to ControlMode(m.optBoolean("turbo"), m.optBoolean("toggle"), m.optBoolean("aim"), m.optBoolean("hidden"))
        }.toMap()
    }.getOrDefault(emptyMap())

    fun decode(text: String?): Map<String, ControlEdit> = runCatching {
        val o = JSONObject(text ?: return emptyMap())
        o.keys().asSequence().mapNotNull { k ->
            val e = o.optJSONObject(k) ?: return@mapNotNull null
            k to ControlEdit(e.optDouble("dx", 0.0).toFloat(), e.optDouble("dy", 0.0).toFloat(), e.optDouble("s", 1.0).toFloat())
        }.toMap()
    }.getOrDefault(emptyMap())
}
