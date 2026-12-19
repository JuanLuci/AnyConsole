package com.anyconsole.shell.game

import android.view.KeyEvent
import com.anyconsole.core.ICore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PadMappingTest {

    @Test
    fun defaultCoversEveryEditorButtonOnce() {
        assertEquals(PadMapping.BUTTONS.toSet(), PadMapping.DEFAULT.values.toSet())
        assertEquals(PadMapping.BUTTONS.size, PadMapping.DEFAULT.size)
    }

    @Test
    fun assignMovesTheKeyAndFreesTheOldOne() {
        // Swapping A and B: the controller's X goes to A; A's old BUTTON_A is left unbound.
        val m = PadMapping.assigned(PadMapping.DEFAULT, ICore.BUTTON_A, KeyEvent.KEYCODE_BUTTON_X)
        assertEquals(ICore.BUTTON_A, m[KeyEvent.KEYCODE_BUTTON_X])
        assertNull(m[KeyEvent.KEYCODE_BUTTON_A])
        assertTrue("RetroPad X was left without a key", ICore.BUTTON_X !in m.values)
        assertEquals(1, m.values.count { it == ICore.BUTTON_A })
    }

    @Test
    fun encodeDecodeRoundTrip() {
        val m = PadMapping.assigned(PadMapping.DEFAULT, ICore.BUTTON_START, KeyEvent.KEYCODE_ENTER)
        assertEquals(m, PadMapping.decode(PadMapping.encode(m)))
        assertNull(PadMapping.decode(null))
        assertEquals(emptyMap<Int, Int>(), PadMapping.decode(""))
        // Garbage and bits that aren't buttons are dropped.
        assertEquals(mapOf(66 to ICore.BUTTON_A), PadMapping.decode("66:16,x:1,7:3,9"))
    }

    @Test
    fun fastForwardIsAKeyOfItsOwn() {
        assertTrue(PadMapping.FAST_FORWARD !in PadMapping.DEFAULT.values)
        assertTrue(PadMapping.FAST_FORWARD in PadMapping.EDITABLE)
        assertTrue("outside the core's bits", PadMapping.BUTTONS.none { it and PadMapping.FAST_FORWARD != 0 })
        val m = PadMapping.assigned(PadMapping.DEFAULT, PadMapping.FAST_FORWARD, KeyEvent.KEYCODE_BUTTON_THUMBR)
        assertEquals(PadMapping.FAST_FORWARD, m[KeyEvent.KEYCODE_BUTTON_THUMBR])
        assertEquals(m, PadMapping.decode(PadMapping.encode(m)))
    }

    @Test
    fun keyNameIsShort() {
        assertEquals("L1", PadMapping.keyName(0, "KEYCODE_BUTTON_L1"))
        assertEquals("SPACE", PadMapping.keyName(0, "KEYCODE_SPACE"))
    }

    @Test
    fun systemKeysAreReserved() {
        assertTrue(PadMapping.reserved(KeyEvent.KEYCODE_BACK))
        assertTrue(PadMapping.reserved(KeyEvent.KEYCODE_BUTTON_MODE))
        assertTrue(!PadMapping.reserved(KeyEvent.KEYCODE_BUTTON_A))
    }

    /** In-memory SharedPreferences (only what [PadMapping] uses). */
    private class Prefs : android.content.SharedPreferences {
        val data = HashMap<String, String>()
        override fun getAll(): Map<String, *> = data
        override fun getString(key: String, defValue: String?) = data[key] ?: defValue
        override fun getStringSet(key: String, defValues: Set<String>?) = defValues
        override fun getInt(key: String, defValue: Int) = defValue
        override fun getLong(key: String, defValue: Long) = defValue
        override fun getFloat(key: String, defValue: Float) = defValue
        override fun getBoolean(key: String, defValue: Boolean) = defValue
        override fun contains(key: String) = key in data
        override fun registerOnSharedPreferenceChangeListener(l: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) = Unit
        override fun unregisterOnSharedPreferenceChangeListener(l: android.content.SharedPreferences.OnSharedPreferenceChangeListener?) = Unit
        override fun edit(): android.content.SharedPreferences.Editor = object : android.content.SharedPreferences.Editor {
            override fun putString(key: String, value: String?) = apply { if (value == null) data.remove(key) else data[key] = value }
            override fun putStringSet(key: String, values: Set<String>?) = this
            override fun putInt(key: String, value: Int) = this
            override fun putLong(key: String, value: Long) = this
            override fun putFloat(key: String, value: Float) = this
            override fun putBoolean(key: String, value: Boolean) = this
            override fun remove(key: String) = apply { data.remove(key) }
            override fun clear() = apply { data.clear() }
            override fun commit() = true
            override fun apply() = Unit
        }
    }

    @Test
    fun valeOMaisEspecifico() {
        val prefs = Prefs()
        val m = PadMapping(prefs, "snes", "jogo")
        assertEquals(PadMapping.Scope.ALL, m.scope())
        assertEquals(PadMapping.DEFAULT, m.map())
        m.assign(PadMapping.Scope.CONSOLE, ICore.BUTTON_A, KeyEvent.KEYCODE_SPACE)
        assertEquals(PadMapping.Scope.CONSOLE, m.scope())
        assertEquals(ICore.BUTTON_A, m.map()[KeyEvent.KEYCODE_SPACE])
        // The general one doesn't change, and another console doesn't see it.
        assertEquals(PadMapping.DEFAULT, m.map(PadMapping.Scope.ALL))
        assertEquals(PadMapping.DEFAULT, PadMapping(prefs, "nes", "outro").map())
        // The game starts from the console's.
        m.assign(PadMapping.Scope.GAME, ICore.BUTTON_B, KeyEvent.KEYCODE_ENTER)
        assertEquals(ICore.BUTTON_A, m.map()[KeyEvent.KEYCODE_SPACE])
        assertEquals(ICore.BUTTON_B, m.map()[KeyEvent.KEYCODE_ENTER])
        assertEquals(PadMapping.Scope.GAME, m.scope())
        m.reset(PadMapping.Scope.GAME)
        assertEquals(PadMapping.Scope.CONSOLE, m.scope())
        assertNull(m.map()[KeyEvent.KEYCODE_ENTER])
        // With no console or game, only the general one.
        assertEquals(listOf(PadMapping.Scope.ALL), PadMapping(prefs).scopes())
    }
}
