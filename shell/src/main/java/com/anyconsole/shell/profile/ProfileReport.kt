package com.anyconsole.shell.profile

import java.util.Locale

/** An installed core, as the problem report lists it. */
data class ReportCore(
    val label: String,
    val console: String,
    /** [ProfileCores.id]; null for a third-party core. */
    val profileId: String?,
)

/** The device profile's part of "Report a problem". */
object ProfileReport {

    /**
     * The tier, the raw values it came from and, for each installed core, the rules that
     * apply. With the switch off ([enabled] false) the rules are still listed, marked as
     * not sent, so a report says what turning it on would do.
     */
    fun text(enabled: Boolean, device: DeviceReading, rules: List<ProfileRule>, cores: List<ReportCore>): String = buildString {
        val info = device.info
        val known = DeviceTiers.knownChip(info.socModel) != null
        appendLine("device profile: ${if (enabled) "on" else "off"}")
        appendLine("  tier: ${DeviceTiers.of(info)} (chip ${if (known) "known" else "not in the list"})")
        appendLine("  SOC_MANUFACTURER: ${raw(device.socManufacturer)}")
        appendLine("  SOC_MODEL: ${raw(device.socModel)}")
        appendLine("  BOARD: ${raw(device.board)}")
        val gib = String.format(Locale.US, "%.2f", device.totalRamBytes / (1L shl 30).toDouble())
        appendLine("  RAM: ${device.totalRamBytes} bytes ($gib GiB)")
        appendLine(if (enabled) "  rules:" else "  rules (not sent, the switch is off):")
        if (cores.isEmpty()) appendLine("    (no cores)")
        for (core in cores) {
            val what = when (val id = core.profileId) {
                null -> "third-party core, no profile"
                else -> ProfileResolver.resolve(rules, info, id, core.console).settings.entries
                    .joinToString { (key, s) -> "${s.rule} ($key=${s.value})" }
                    .ifEmpty { "none" }
            }
            appendLine("    ${core.console}: ${core.label}: $what")
        }
    }

    /** Quoted, so blanks and "unknown" show as they came; null: Android didn't have the field. */
    private fun raw(value: String?): String = if (value == null) "(not reported)" else "\"$value\""
}
