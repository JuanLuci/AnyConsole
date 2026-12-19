package com.anyconsole.shell.ui.theme

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject

/**
 * Palette in use and palettes created by the user, in SharedPreferences.
 * The built-in ones live in the code ([Presets]); only their id goes here.
 */
class ThemeStore private constructor(context: Context) {

    data class State(val active: Palette, val custom: List<Palette>)

    private val prefs = context.applicationContext.getSharedPreferences("theme", Context.MODE_PRIVATE)
    private val _state = MutableStateFlow(load())
    val state: StateFlow<State> = _state.asStateFlow()

    fun apply(id: String) {
        val s = _state.value
        val palette = Presets.byId(id) ?: s.custom.firstOrNull { it.id == id } ?: return
        commit(s.copy(active = palette))
    }

    /** Creates (empty id) or updates a user palette and switches to it. */
    fun save(palette: Palette): Palette {
        require(!palette.isPreset) { "a preset palette is not editable: ${palette.id}" }
        val s = _state.value
        val saved = if (palette.id.isEmpty()) palette.copy(id = newId(s.custom)) else palette
        val custom = if (s.custom.any { it.id == saved.id }) {
            s.custom.map { if (it.id == saved.id) saved else it }
        } else {
            s.custom + saved
        }
        commit(State(active = saved, custom = custom))
        return saved
    }

    /** Deletes a user palette. If it was in use, falls back to the default. */
    fun delete(id: String) {
        val s = _state.value
        val active = if (s.active.id == id) Presets.default else s.active
        commit(State(active = active, custom = s.custom.filterNot { it.id == id }))
    }

    /** Smallest free number for "My palette N". */
    fun nextNumber(nameFor: (Int) -> String): Int {
        val names = _state.value.custom.map { it.name }.toSet()
        return generateSequence(1) { it + 1 }.first { nameFor(it) !in names }
    }

    private fun newId(existing: List<Palette>): String {
        var n = System.currentTimeMillis()
        while (existing.any { it.id == Palette.CUSTOM_PREFIX + n.toString(36) }) n++
        return Palette.CUSTOM_PREFIX + n.toString(36)
    }

    private fun commit(s: State) {
        _state.value = s
        val arr = JSONArray()
        s.custom.forEach { arr.put(toJson(it)) }
        prefs.edit().putString(KEY_ACTIVE, s.active.id).putString(KEY_CUSTOM, arr.toString()).apply()
    }

    private fun load(): State {
        val custom = runCatching {
            val arr = JSONArray(prefs.getString(KEY_CUSTOM, "[]"))
            (0 until arr.length()).mapNotNull { fromJson(arr.getJSONObject(it)) }
        }.getOrDefault(emptyList())
        val activeId = prefs.getString(KEY_ACTIVE, null)
        val active = activeId?.let { id -> Presets.byId(id) ?: custom.firstOrNull { it.id == id } } ?: Presets.default
        return State(active, custom)
    }

    private fun toJson(p: Palette) = JSONObject()
        .put("id", p.id)
        .put("name", p.name)
        .put("background", PaletteMath.toHex(p.background))
        .put("surface", PaletteMath.toHex(p.surface))
        .put("accent", PaletteMath.toHex(p.accent))
        .put("text", PaletteMath.toHex(p.text))

    private fun fromJson(o: JSONObject): Palette? {
        fun color(key: String) = PaletteMath.parseHex(o.optString(key))
        return Palette(
            id = o.optString("id").takeIf { it.startsWith(Palette.CUSTOM_PREFIX) } ?: return null,
            name = o.optString("name"),
            background = color("background") ?: return null,
            surface = color("surface") ?: return null,
            accent = color("accent") ?: return null,
            text = color("text") ?: return null,
        )
    }

    companion object {
        private const val KEY_ACTIVE = "active"
        private const val KEY_CUSTOM = "custom"

        @Volatile private var instance: ThemeStore? = null

        fun get(context: Context): ThemeStore =
            instance ?: synchronized(this) { instance ?: ThemeStore(context).also { instance = it } }
    }
}
