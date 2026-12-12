package com.anyconsole.shell.profile

import org.json.JSONArray
import org.json.JSONObject

/**
 * One rule from the device profiles asset (see docs/device-profiles.md): when it
 * applies, and which core options it sets. A missing condition matches anything.
 */
data class ProfileRule(
    val id: String,
    /** Empty: any tier. */
    val tiers: Set<DeviceTier> = emptySet(),
    /** Matched against the whole [DeviceInfo.socModel], ignoring case. */
    val chip: Regex? = null,
    /** The core's id in the catalog ("ppsspp", "dolphin"). */
    val core: String? = null,
    /** Console id, as in the core manifests ("psp", "gc", "wii"). */
    val console: String? = null,
    /** Core option key to value. */
    val options: Map<String, String>,
    /** Link to where the core declares these options. */
    val source: String,
) {
    fun matches(device: DeviceInfo, tier: DeviceTier, core: String, console: String): Boolean =
        (tiers.isEmpty() || tier in tiers) &&
            (chip == null || chip.matches(device.socModel)) &&
            (this.core == null || this.core == core) &&
            (this.console == null || this.console == console)

    /**
     * Higher is more specific. Each condition outweighs all the ones after it put
     * together: chip, then core, then console, then tier.
     */
    val specificity: Int
        get() = (if (chip != null) 8 else 0) +
            (if (core != null) 4 else 0) +
            (if (console != null) 2 else 0) +
            (if (tiers.isNotEmpty()) 1 else 0)

    companion object {
        /** The rules shipped with the app, in the shell's assets. */
        const val ASSET = "device_profiles.json"
        const val FORMAT = 1

        private val TOP_FIELDS = setOf("format", "rules")
        private val RULE_FIELDS = setOf("id", "match", "options", "source")
        private val MATCH_FIELDS = setOf("tiers", "chip", "core", "console")

        /**
         * Parses the whole asset. Anything wrong (bad JSON, another format, an unknown
         * field, a wrong type, a rule without a source) gives no rules at all: a half
         * read file could set options nobody meant.
         */
        fun parse(json: String?): List<ProfileRule> = runCatching {
            val root = JSONObject(json ?: return emptyList())
            onlyFields(root, TOP_FIELDS)
            require(root.get("format") == FORMAT)
            val array = root.get("rules") as JSONArray
            val rules = (0 until array.length()).map { rule(array.get(it) as JSONObject) }
            require(rules.map { it.id }.toSet().size == rules.size) { "duplicate id" }
            rules
        }.getOrDefault(emptyList())

        private fun rule(o: JSONObject): ProfileRule {
            onlyFields(o, RULE_FIELDS)
            val match = o.opt("match")?.let { it as JSONObject } ?: JSONObject()
            onlyFields(match, MATCH_FIELDS)
            val options = o.get("options") as JSONObject
            require(options.length() > 0)
            val source = text(o, "source")!!
            require(source.startsWith("https://"))
            return ProfileRule(
                id = text(o, "id")!!,
                tiers = (match.opt("tiers") as JSONArray?)
                    ?.let { t -> (0 until t.length()).map { DeviceTier.valueOf(t.get(it) as String) }.toSet() }
                    ?.also { require(it.isNotEmpty()) }
                    .orEmpty(),
                chip = text(match, "chip")?.let { Regex(it, RegexOption.IGNORE_CASE) },
                core = text(match, "core"),
                console = text(match, "console"),
                options = names(options).associateWith { k ->
                    // Only strings: a number would reach the core in a form it may not expect.
                    (options.get(k) as String).also { require(k.isNotBlank()) }
                },
                source = source,
            )
        }

        private fun onlyFields(o: JSONObject, allowed: Set<String>) {
            val unknown = names(o) - allowed
            require(unknown.isEmpty()) { "unknown field: $unknown" }
        }

        // keys(), not keySet(): Android's org.json hides keySet().
        private fun names(o: JSONObject): Set<String> = o.keys().asSequence().toSet()

        /** A present field must be a non-blank string; a missing one is null. */
        private fun text(o: JSONObject, key: String): String? {
            if (!o.has(key)) return null
            val v = o.get(key) as String
            require(v.isNotBlank())
            return v
        }
    }
}
