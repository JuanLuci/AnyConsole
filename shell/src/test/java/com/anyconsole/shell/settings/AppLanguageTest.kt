package com.anyconsole.shell.settings

import android.content.SharedPreferences
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class AppLanguageTest {

    @Test
    fun theSavedChoiceIsReadBack() {
        val prefs = Prefs()
        val saved = AppLanguage.Saved(prefs)
        // Nothing saved: same as the phone.
        assertNull(saved.tag)
        saved.tag = "pt-BR"
        assertEquals("pt-BR", saved.tag)
        assertEquals("pt-BR", prefs.data["language"])
        saved.tag = "en"
        assertEquals("en", saved.tag)
        // Back to the phone's: nothing is kept.
        saved.tag = null
        assertNull(saved.tag)
        assertEquals(emptyMap<String, String>(), prefs.data)
    }

    @Test
    fun anUnknownSavedValueIsThePhonesLanguage() {
        val prefs = Prefs()
        prefs.data["language"] = "xx-YY"
        assertNull(AppLanguage.Saved(prefs).tag)
        // Nor is one written.
        AppLanguage.Saved(prefs).tag = "klingon"
        assertEquals(emptyMap<String, String>(), prefs.data)
    }

    @Test
    fun valuesFromTheSystemBecomeOneOfTheLanguages() {
        assertEquals("pt-BR", AppLanguage.parse("pt-BR"))
        assertEquals("pt-BR", AppLanguage.parse("pt-br"))
        assertEquals("en", AppLanguage.parse("en"))
        // Another English is still English; another Portuguese isn't Brazil's.
        assertEquals("en", AppLanguage.parse("en-GB"))
        assertNull(AppLanguage.parse("pt-PT"))
        assertNull(AppLanguage.parse("fr"))
        assertNull(AppLanguage.parse(""))
        assertNull(AppLanguage.parse(null))
    }

    @Test
    fun settingsGoesThroughThePhonesLanguageFirst() {
        assertEquals(AppLanguage.TAGS.first(), AppLanguage.next(null))
        assertEquals("pt-BR", AppLanguage.next("en"))
        assertNull(AppLanguage.next(AppLanguage.TAGS.last()))
        assertEquals(AppLanguage.TAGS.first(), AppLanguage.next("bogus"))
    }

    @Test
    fun eachLanguageIsNamedInItself() {
        assertEquals("English", AppLanguage.nameOf("en"))
        assertEquals("Português (Brasil)", AppLanguage.nameOf("pt-BR"))
    }

    /** In-memory SharedPreferences (only what [AppLanguage.Saved] uses). */
    private class Prefs : SharedPreferences {
        val data = HashMap<String, String>()
        override fun getAll(): Map<String, *> = data
        override fun getString(key: String, defValue: String?) = data[key] ?: defValue
        override fun getStringSet(key: String, defValues: Set<String>?) = defValues
        override fun getInt(key: String, defValue: Int) = defValue
        override fun getLong(key: String, defValue: Long) = defValue
        override fun getFloat(key: String, defValue: Float) = defValue
        override fun getBoolean(key: String, defValue: Boolean) = defValue
        override fun contains(key: String) = key in data
        override fun registerOnSharedPreferenceChangeListener(l: SharedPreferences.OnSharedPreferenceChangeListener?) = Unit
        override fun unregisterOnSharedPreferenceChangeListener(l: SharedPreferences.OnSharedPreferenceChangeListener?) = Unit
        override fun edit(): SharedPreferences.Editor = object : SharedPreferences.Editor {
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
