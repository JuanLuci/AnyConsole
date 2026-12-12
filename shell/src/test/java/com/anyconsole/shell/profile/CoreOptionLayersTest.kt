package com.anyconsole.shell.profile

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreOptionLayersTest {

    private val profile = mapOf("res" to "2x", "fast" to "on")

    @Test
    fun nothingSetSendsNothing() {
        // The core's and the plugin's defaults stay: the shell sends no key for them.
        assertEquals(emptyMap<String, String>(), CoreOptionLayers().merged())
        assertNull(CoreOptionLayers().source("res"))
    }

    @Test
    fun theProfileOverTheDefaults() {
        val layers = CoreOptionLayers(profile = profile)
        assertEquals(profile, layers.merged())
        assertEquals(OptionSource.PROFILE, layers.source("res"))
    }

    @Test
    fun theUsersChoiceForTheCoreOverTheProfile() {
        val layers = CoreOptionLayers(profile = profile, core = mapOf("res" to "1x", "other" to "a"))
        assertEquals(mapOf("res" to "1x", "fast" to "on", "other" to "a"), layers.merged())
        assertEquals(OptionSource.CORE, layers.source("res"))
        assertEquals(OptionSource.PROFILE, layers.source("fast"))
    }

    @Test
    fun theUsersChoiceForTheGameOverEverything() {
        val layers = CoreOptionLayers(profile = profile, core = mapOf("res" to "1x"), game = mapOf("res" to "3x", "fast" to "off"))
        assertEquals(mapOf("res" to "3x", "fast" to "off"), layers.merged())
        assertEquals(OptionSource.GAME, layers.source("res"))
        assertEquals(OptionSource.GAME, layers.source("fast"))
    }

    @Test
    fun withoutAProfileItIsWhatWasSentBefore() {
        // The switch off: the same keys, values and order as coreOptions.saved() + gameCoreOptions.saved().
        val core = linkedMapOf("b" to "1", "a" to "2")
        val game = linkedMapOf("c" to "3", "a" to "4")
        val merged = CoreOptionLayers(core = core, game = game).merged()
        assertEquals(core + game, merged)
        assertEquals((core + game).entries.toList(), merged.entries.toList())
    }

    @Test
    fun automaticOnlyWhenTheProfileDecidesAndTheCoreTookIt() {
        val layers = CoreOptionLayers(profile = profile, core = mapOf("fast" to "on"))
        assertTrue(layers.isAutomatic("res", "2x"))
        // The core kept another value (it refused the profile's, or the option applies next game).
        assertFalse(layers.isAutomatic("res", "1x"))
        // Same value, but the user chose it.
        assertFalse(layers.isAutomatic("fast", "on"))
        assertFalse(layers.isAutomatic("missing", "x"))
    }

    @Test
    fun backToAutomaticForTheCore() {
        val layers = CoreOptionLayers(profile = profile, core = mapOf("res" to "1x", "other" to "a"))
        assertTrue(layers.canGoAutomatic("res", perGame = false))
        // Not set by the user, or not in the profile: nothing to go back to.
        assertFalse(layers.canGoAutomatic("fast", perGame = false))
        assertFalse(layers.canGoAutomatic("other", perGame = false))
        // The game's own value would still win.
        assertFalse(CoreOptionLayers(profile, core = mapOf("res" to "1x"), game = mapOf("res" to "3x")).canGoAutomatic("res", perGame = false))
    }

    @Test
    fun backToAutomaticForTheGame() {
        assertTrue(CoreOptionLayers(profile, game = mapOf("res" to "3x")).canGoAutomatic("res", perGame = true))
        // Forgetting the game's value would bring back the core's, not the profile's.
        assertFalse(CoreOptionLayers(profile, core = mapOf("res" to "1x"), game = mapOf("res" to "3x")).canGoAutomatic("res", perGame = true))
        assertFalse(CoreOptionLayers(profile, core = mapOf("res" to "1x")).canGoAutomatic("res", perGame = true))
    }
}
