package com.anyconsole.shell.touch

import android.content.SharedPreferences
import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Action buttons, combos, aim curve and controller export/import. */
class TouchExtrasTest {

    private val w = 2400f
    private val h = 1080f
    private val dp = 2.75f

    @Test
    fun acelerarSegurandoOuTravado() {
        val cs = TouchLayout.layout("snes", w, h, dp)
        val fast = cs.first { it.action == TouchLayout.ACTION_FAST }
        val rewind = cs.first { it.action == TouchLayout.ACTION_REWIND }
        val t = TouchTracker().apply { controls = cs }
        t.down(1, fast.cx, fast.cy)
        assertEquals(TouchLayout.ACTION_FAST, t.output().actions)
        // Doesn't go to the game.
        assertEquals(0, t.output().bits)
        t.up(1)
        assertEquals(0, t.output().actions)
        // Lock: one tap turns it on, another turns it off.
        t.config = t.config.copy(modes = mapOf(TouchEdits.key(rewind) to ControlMode(toggle = true)))
        t.down(2, rewind.cx, rewind.cy)
        t.up(2)
        assertEquals(TouchLayout.ACTION_REWIND, t.output().actions)
        t.down(3, rewind.cx, rewind.cy)
        t.up(3)
        assertEquals(0, t.output().actions)
    }

    @Test
    fun combinadoApertaOsDois() {
        val bits = ICore.BUTTON_A or ICore.BUTTON_B
        val extras = TouchLayout.extras("nes", listOf(bits), w, h, dp)
        // On the NES "B" is BUTTON_A and "A" is BUTTON_B.
        assertEquals("B+A", extras.single().label)
        val t = TouchTracker().apply { controls = TouchLayout.layout("nes", w, h, dp) + extras }
        val c = extras.single()
        t.down(1, c.cx, c.cy)
        assertEquals(bits, t.output().bits)
        assertTrue(TouchLayout.buttons("ps2").any { it.second == ICore.BUTTON_R3 })
        assertFalse(TouchLayout.buttons("nes").any { it.second == ICore.BUTTON_L3 })
    }

    @Test
    fun curvaDaMiraDaMaisPrecisaoDevagar() {
        val (linear, _) = AimCurve.shape(0.3f, 0f, 0f)
        val (strong, _) = AimCurve.shape(0.3f, 0f, 0f, 2f)
        assertEquals(0.3f, linear, 0.001f)
        assertEquals(0.09f, strong, 0.001f)
        // At the end of the travel both reach 1.
        assertEquals(1f, AimCurve.shape(1f, 0f, 0f, 2f).first, 0.001f)
        assertEquals(1.5f, AimPrefs().nextCurve().curve)
        assertEquals(1.25f, AimPrefs().nextVertical().verticalRatio)
    }

    @Test
    fun miraVerticalMaisLenta() {
        val t = TouchTracker().apply {
            controls = TouchLayout.layout("ps2", w, h, dp)
            width = w
            config = AimPrefs(antiDeadzone = 0f, verticalRatio = 0.5f).config(dp, emptyMap())
        }
        val x = w * 0.62f
        var y = h * 0.4f
        t.down(1, x, y, 0)
        for (k in 1..10) {
            y += 0.5f * dp * 4
            t.move(1, x, y, k * 4L)
        }
        assertEquals(0.25f, t.output(40).ry, 0.01f)
    }

    /** In-memory SharedPreferences. */
    private class Prefs : SharedPreferences {
        val data = HashMap<String, Any>()
        override fun getAll(): Map<String, *> = data
        override fun getString(key: String, defValue: String?) = data[key] as String? ?: defValue
        override fun getStringSet(key: String, defValues: Set<String>?) = defValues
        override fun getInt(key: String, defValue: Int) = data[key] as Int? ?: defValue
        override fun getLong(key: String, defValue: Long) = defValue
        override fun getFloat(key: String, defValue: Float) = data[key] as Float? ?: defValue
        override fun getBoolean(key: String, defValue: Boolean) = data[key] as Boolean? ?: defValue
        override fun contains(key: String) = key in data
        override fun registerOnSharedPreferenceChangeListener(l: SharedPreferences.OnSharedPreferenceChangeListener?) = Unit
        override fun unregisterOnSharedPreferenceChangeListener(l: SharedPreferences.OnSharedPreferenceChangeListener?) = Unit
        override fun edit(): SharedPreferences.Editor = object : SharedPreferences.Editor {
            override fun putString(key: String, value: String?) = apply { if (value == null) data.remove(key) else data[key] = value }
            override fun putStringSet(key: String, values: Set<String>?) = this
            override fun putInt(key: String, value: Int) = apply { data[key] = value }
            override fun putLong(key: String, value: Long) = this
            override fun putFloat(key: String, value: Float) = apply { data[key] = value }
            override fun putBoolean(key: String, value: Boolean) = apply { data[key] = value }
            override fun remove(key: String) = apply { data.remove(key) }
            override fun clear() = apply { data.clear() }
            override fun commit() = true
            override fun apply() = Unit
        }
    }

    @Test
    fun layoutDoJogoEExportar() {
        val s = TouchSettings(Prefs())
        val moved = mapOf("ROUND:A:16:0" to ControlEdit(dx = 0.1f))
        s.saveEdits("snes", false, moved)
        // Without its own layout, the game uses the console's.
        assertEquals(moved, s.edits("snes", false, "jogo"))
        s.setOwnLayout("snes", "jogo", true)
        val own = mapOf("ROUND:A:16:0" to ControlEdit(dy = 0.2f))
        s.saveEdits("snes", false, own, "jogo")
        assertEquals(own, s.edits("snes", false, "jogo"))
        assertEquals(moved, s.edits("snes", false))
        s.setOwnLayout("snes", "jogo", false)
        assertEquals(moved, s.edits("snes", false, "jogo"))

        s.saveExtras("snes", listOf(ICore.BUTTON_A or ICore.BUTTON_B))
        s.saveModes("snes", mapOf("ROUND:B:32:0" to ControlMode(turbo = true)))
        val text = s.export("snes")
        val other = TouchSettings(Prefs())
        assertTrue(other.import("snes", text))
        assertEquals(moved, other.edits("snes", false))
        assertEquals(s.extras("snes"), other.extras("snes"))
        assertEquals(s.modes("snes"), other.modes("snes"))
        assertFalse(other.import("snes", "{\"outra\":1}"))
        assertFalse(other.import("snes", "lixo"))
    }
}
