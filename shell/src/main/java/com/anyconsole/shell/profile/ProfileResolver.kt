package com.anyconsole.shell.profile

/** A core option the device profile sets, and the rule it came from. */
data class ProfileSetting(val value: String, val rule: String)

/** What the profile gives one core on one device. */
data class DeviceProfile(val tier: DeviceTier, val settings: Map<String, ProfileSetting>) {
    /** Just the core options, key to value. */
    val options: Map<String, String> get() = settings.mapValues { it.value.value }
}

object ProfileResolver {

    /**
     * The core options for [core] running [console] on [device]. Each option is decided
     * on its own: of the matching rules that set it, the most specific wins
     * ([ProfileRule.specificity]); between equally specific rules, the later one in the
     * file wins.
     */
    fun resolve(rules: List<ProfileRule>, device: DeviceInfo, core: String, console: String): DeviceProfile {
        val tier = DeviceTiers.of(device)
        val settings = LinkedHashMap<String, ProfileSetting>()
        // sortedBy is stable, so equal rules keep the file's order and the later one writes last.
        rules.filter { it.matches(device, tier, core, console) }
            .sortedBy { it.specificity }
            .forEach { rule -> rule.options.forEach { (k, v) -> settings[k] = ProfileSetting(v, rule.id) } }
        return DeviceProfile(tier, settings)
    }

    /** Same, straight from the asset's text; a broken file gives no options. */
    fun resolve(json: String?, device: DeviceInfo, core: String, console: String): DeviceProfile =
        resolve(ProfileRule.parse(json), device, core, console)
}
