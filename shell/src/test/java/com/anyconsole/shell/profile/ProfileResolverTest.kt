package com.anyconsole.shell.profile

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ProfileResolverTest {

    private val gib = 1L shl 30
    private val sm8550 = DeviceInfo("QTI", "SM8550", 11 * gib, 34) // HIGH
    private val unknown = DeviceInfo("", "", 5 * gib, 30) // MID by RAM

    private fun rule(
        id: String,
        tiers: Set<DeviceTier> = emptySet(),
        chip: String? = null,
        core: String? = null,
        console: String? = null,
        options: Map<String, String>,
    ) = ProfileRule(id, tiers, chip?.let { Regex(it, RegexOption.IGNORE_CASE) }, core, console, options, "https://example.org")

    @Test
    fun onlyMatchingRulesApply() {
        val rules = listOf(
            rule("high", tiers = setOf(DeviceTier.HIGH), core = "ppsspp", options = mapOf("res" to "2")),
            rule("other-core", core = "dolphin", options = mapOf("scale" to "2")),
            rule("other-console", console = "ps2", options = mapOf("up" to "2x")),
            rule("low", tiers = setOf(DeviceTier.LOW, DeviceTier.MID), core = "ppsspp", options = mapOf("frameskip" to "1")),
        )
        val profile = ProfileResolver.resolve(rules, sm8550, "ppsspp", "psp")
        assertEquals(DeviceTier.HIGH, profile.tier)
        assertEquals(mapOf("res" to "2"), profile.options)
        assertEquals(mapOf("res" to ProfileSetting("2", "high")), profile.settings)

        assertEquals(mapOf("frameskip" to "1"), ProfileResolver.resolve(rules, unknown, "ppsspp", "psp").options)
    }

    @Test
    fun moreSpecificRuleWins() {
        // Written least specific last, so the file's order can't be what decides.
        val rules = listOf(
            rule("chip", chip = "SM85.0", options = mapOf("k" to "chip")),
            rule("core", core = "ppsspp", options = mapOf("k" to "core")),
            rule("console", console = "psp", options = mapOf("k" to "console")),
            rule("tier", tiers = setOf(DeviceTier.HIGH), options = mapOf("k" to "tier")),
            rule("any", options = mapOf("k" to "any")),
        )
        fun winner(rules: List<ProfileRule>) = ProfileResolver.resolve(rules, sm8550, "ppsspp", "psp").settings.getValue("k").rule

        assertEquals("chip", winner(rules))
        assertEquals("core", winner(rules.drop(1)))
        assertEquals("console", winner(rules.drop(2)))
        assertEquals("tier", winner(rules.drop(3)))
        assertEquals("any", winner(rules.drop(4)))
    }

    @Test
    fun chipOutweighsEverythingElseTogether() {
        val rules = listOf(
            rule("chip", chip = "sm8550", options = mapOf("k" to "chip")),
            rule("rest", tiers = setOf(DeviceTier.HIGH), core = "ppsspp", console = "psp", options = mapOf("k" to "rest")),
        )
        assertEquals("chip", ProfileResolver.resolve(rules, sm8550, "ppsspp", "psp").settings.getValue("k").rule)
    }

    @Test
    fun betweenEqualRulesTheLaterWins() {
        val rules = listOf(
            rule("first", core = "ppsspp", options = mapOf("k" to "1")),
            rule("second", core = "ppsspp", options = mapOf("k" to "2")),
        )
        assertEquals(ProfileSetting("2", "second"), ProfileResolver.resolve(rules, sm8550, "ppsspp", "psp").settings["k"])
    }

    @Test
    fun eachOptionIsDecidedOnItsOwn() {
        val rules = listOf(
            rule("core", core = "ppsspp", options = mapOf("a" to "core", "b" to "core")),
            rule("chip", chip = "SM8550", core = "ppsspp", options = mapOf("a" to "chip")),
        )
        assertEquals(
            mapOf("a" to ProfileSetting("chip", "chip"), "b" to ProfileSetting("core", "core")),
            ProfileResolver.resolve(rules, sm8550, "ppsspp", "psp").settings,
        )
    }

    @Test
    fun chipMatchesTheWholeModelIgnoringCase() {
        val rules = listOf(rule("r", chip = "sm855", options = mapOf("k" to "v")))
        assertTrue(ProfileResolver.resolve(rules, sm8550, "ppsspp", "psp").options.isEmpty())
        val exact = listOf(rule("r", chip = "sm8550", options = mapOf("k" to "v")))
        assertEquals(mapOf("k" to "v"), ProfileResolver.resolve(exact, sm8550, "ppsspp", "psp").options)
        // No chip known: a chip rule can't match.
        assertTrue(ProfileResolver.resolve(listOf(rule("r", chip = ".*x", options = mapOf("k" to "v"))), unknown, "ppsspp", "psp").options.isEmpty())
    }

    @Test
    fun parsesTheFormat() {
        val json = """
            {"format": 1, "rules": [
              {"id": "a", "match": {"tiers": ["HIGH", "TOP"], "chip": "SM8.*", "core": "ppsspp", "console": "psp"},
               "options": {"ppsspp_internal_resolution": "960x544"}, "source": "https://example.org/a"},
              {"id": "b", "options": {"x": "1"}, "source": "https://example.org/b"}
            ]}
        """
        val rules = ProfileRule.parse(json)
        assertEquals(listOf("a", "b"), rules.map { it.id })
        val a = rules[0]
        assertEquals(setOf(DeviceTier.HIGH, DeviceTier.TOP), a.tiers)
        assertEquals("ppsspp", a.core)
        assertEquals("psp", a.console)
        assertTrue(a.chip!!.matches("sm8550"))
        assertEquals(mapOf("ppsspp_internal_resolution" to "960x544"), a.options)
        assertEquals(ProfileRule("b", options = mapOf("x" to "1"), source = "https://example.org/b"), rules[1])
        assertEquals(mapOf("ppsspp_internal_resolution" to "960x544", "x" to "1"), ProfileResolver.resolve(json, sm8550, "ppsspp", "psp").options)
    }

    @Test
    fun anythingWrongGivesNoRules() {
        val good = """{"id": "a", "match": {"core": "c"}, "options": {"k": "v"}, "source": "https://example.org"}"""
        fun file(rule: String, top: String = "\"format\": 1") = """{$top, "rules": [$good, $rule]}"""
        // The good rule alone parses.
        assertEquals(1, ProfileRule.parse("""{"format": 1, "rules": [$good]}""").size)

        val broken = listOf(
            null,
            "",
            "garbage",
            "[]",
            """{"format": 1, "rules": [$good""",
            file(good.replace("\"a\"", "\"b\""), top = "\"format\": 2"),
            file(good.replace("\"a\"", "\"b\""), top = "\"format\": 1, \"extra\": true"),
            file("""{"id": "b", "options": {"k": "v"}, "source": "https://example.org", "note": "x"}"""),
            file("""{"id": "b", "match": {"device": "x"}, "options": {"k": "v"}, "source": "https://example.org"}"""),
            file("""{"id": "b", "match": {"tiers": ["FAST"]}, "options": {"k": "v"}, "source": "https://example.org"}"""),
            file("""{"id": "b", "match": {"tiers": "HIGH"}, "options": {"k": "v"}, "source": "https://example.org"}"""),
            file("""{"id": "b", "match": {"tiers": []}, "options": {"k": "v"}, "source": "https://example.org"}"""),
            file("""{"id": "b", "match": {"chip": "SM8[5"}, "options": {"k": "v"}, "source": "https://example.org"}"""),
            file("""{"id": "b", "options": {"k": "v"}}"""),
            file("""{"id": "b", "options": {"k": "v"}, "source": " "}"""),
            file("""{"id": "b", "options": {"k": "v"}, "source": "http://example.org"}"""),
            file("""{"id": "b", "options": {"k": 2}, "source": "https://example.org"}"""),
            file("""{"id": "b", "options": {}, "source": "https://example.org"}"""),
            file("""{"options": {"k": "v"}, "source": "https://example.org"}"""),
            file(good), // Duplicate id.
        )
        for (json in broken) {
            assertEquals(json, emptyList<ProfileRule>(), ProfileRule.parse(json))
            assertTrue(json, ProfileResolver.resolve(json, sm8550, "c", "psp").settings.isEmpty())
        }
    }
}
