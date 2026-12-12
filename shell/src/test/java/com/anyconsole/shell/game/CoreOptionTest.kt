package com.anyconsole.shell.game

import org.junit.Assert.assertEquals
import org.junit.Test

class CoreOptionTest {

    @Test
    fun parsesTheCoreList() {
        val json = """[{"key":"a","desc":"Filtro \"NTSC\"","value":"on","values":["off","on"]},""" +
            """{"key":"b","desc":"","value":"x","values":["x"]}]"""
        assertEquals(
            listOf(
                CoreOption("a", "Filtro \"NTSC\"", "on", listOf("off", "on")),
                CoreOption("b", "b", "x", listOf("x")),
            ),
            CoreOption.parse(json),
        )
    }

    @Test
    fun skipsBrokenEntriesAndGarbage() {
        assertEquals(emptyList<CoreOption>(), CoreOption.parse("não é json"))
        assertEquals(emptyList<CoreOption>(), CoreOption.parse(null))
        assertEquals(
            listOf("ok"),
            CoreOption.parse("""[{"key":"","values":["1"]},{"key":"semvalores","values":[]},3,{"key":"ok","values":["1"]}]""").map { it.key },
        )
    }

    @Test
    fun nextWrapsAround() {
        val o = CoreOption("k", "K", "2", listOf("1", "2", "3"))
        assertEquals("3", o.next())
        assertEquals("1", o.copy(value = "3").next())
        // Value not in the list: starts from the first.
        assertEquals("1", o.copy(value = "?").next())
    }

    @Test
    fun removeForgetsOnlyThatChoice() {
        val prefs = Prefs()
        val core = CoreOptionStore(prefs, "ppsspp")
        val game = CoreOptionStore(prefs, "ppsspp", "game")
        core.put("res", "1x")
        core.put("fast", "on")
        game.put("res", "3x")
        core.remove("res")
        assertEquals(mapOf("fast" to "on"), core.saved())
        // The game's own choice for the same key is another entry.
        assertEquals(mapOf("res" to "3x"), game.saved())
        game.remove("res")
        assertEquals(emptyMap<String, String>(), game.saved())
    }

    /** In-memory SharedPreferences (only what [CoreOptionStore] uses). */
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
}
