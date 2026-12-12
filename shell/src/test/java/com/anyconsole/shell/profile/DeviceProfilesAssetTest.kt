package com.anyconsole.shell.profile

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The rules the app ships. */
class DeviceProfilesAssetTest {

    // Unit tests run from the module's folder.
    private val text = File("src/main/assets/${ProfileRule.ASSET}").readText()
    private val rules = ProfileRule.parse(text)

    @Test
    fun everyRuleParses() {
        // parse gives nothing at all when one rule is wrong, so a count match means all of them parsed.
        val written = JSONObject(text).getJSONArray("rules").length()
        assertTrue(written > 0)
        assertEquals(written, rules.size)
    }

    @Test
    fun everyRuleNamesItsCoreAndSource() {
        for (rule in rules) {
            assertTrue(rule.id, rule.core != null)
            // A pinned commit, so the link keeps pointing at the code that was read.
            assertTrue(rule.id, Regex("https://github\\.com/[^/]+/[^/]+/blob/[0-9a-f]{40}/.+#L\\d+(-L\\d+)?").matches(rule.source))
        }
    }

    @Test
    fun weakPhonesKeepTheCoresDefaults() {
        val gib = 1L shl 30
        val weak = DeviceInfo("", "", 3 * gib, 29)
        for (core in rules.mapNotNull { it.core }.toSet()) {
            for (console in rules.mapNotNull { it.console }.toSet() + "gc" + "wii") {
                assertTrue("$core/$console", ProfileResolver.resolve(rules, weak, core, console).settings.isEmpty())
            }
        }
    }
}
