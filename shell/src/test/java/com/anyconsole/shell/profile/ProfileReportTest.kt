package com.anyconsole.shell.profile

import org.junit.Assert.assertTrue
import org.junit.Test

class ProfileReportTest {

    private val gib = 1L shl 30
    private val rules = listOf(
        ProfileRule("ppsspp-top", setOf(DeviceTier.TOP), null, "ppsspp", "psp", mapOf("res" to "1440x816"), "https://example.org"),
    )
    private val cores = listOf(
        ReportCore("PPSSPP", "psp", "ppsspp"),
        ReportCore("Dolphin", "gc", "dolphin"),
        ReportCore("Someone's core", "psp", null),
    )

    private fun lines(text: String) = text.lines().map { it.trim() }

    @Test
    fun aKnownChipWithItsRules() {
        val device = DeviceReading(35, "QTI", "SM8750", "sun", 11 * gib)
        val text = lines(ProfileReport.text(true, device, rules, cores))
        assertTrue(text.toString(), "device profile: on" in text)
        assertTrue(text.toString(), "tier: TOP (chip known)" in text)
        assertTrue(text.toString(), "SOC_MANUFACTURER: \"QTI\"" in text)
        assertTrue(text.toString(), "SOC_MODEL: \"SM8750\"" in text)
        assertTrue(text.toString(), "BOARD: \"sun\"" in text)
        assertTrue(text.toString(), "RAM: ${11 * gib} bytes (11.00 GiB)" in text)
        assertTrue(text.toString(), "psp: PPSSPP: ppsspp-top (res=1440x816)" in text)
        assertTrue(text.toString(), "gc: Dolphin: none" in text)
        assertTrue(text.toString(), "psp: Someone's core: third-party core, no profile" in text)
    }

    @Test
    fun anUnknownChipKeepsTheRawValues() {
        // A Tensor phone: not in the list, so judged by RAM, and the report says what it reported.
        val device = DeviceReading(34, "Google", "Tensor G3", "zuma", 7 * gib)
        val text = lines(ProfileReport.text(true, device, rules, cores))
        assertTrue(text.toString(), "tier: MID (chip not in the list)" in text)
        assertTrue(text.toString(), "SOC_MANUFACTURER: \"Google\"" in text)
        assertTrue(text.toString(), "SOC_MODEL: \"Tensor G3\"" in text)
        assertTrue(text.toString(), "psp: PPSSPP: none" in text)
    }

    @Test
    fun belowAndroid12ThereAreNoChipFields() {
        val device = DeviceReading(30, null, null, "kona", 7 * gib)
        val text = lines(ProfileReport.text(true, device, rules, cores))
        assertTrue(text.toString(), "SOC_MODEL: (not reported)" in text)
        assertTrue(text.toString(), "BOARD: \"kona\"" in text)
        // The board stands in for the chip: kona is the SM8250.
        assertTrue(text.toString(), "tier: MID (chip known)" in text)
    }

    @Test
    fun switchedOffStillSaysWhatWouldApply() {
        val device = DeviceReading(35, "QTI", "SM8750", "sun", 11 * gib)
        val text = lines(ProfileReport.text(false, device, rules, cores))
        assertTrue(text.toString(), "device profile: off" in text)
        assertTrue(text.toString(), "rules (not sent, the switch is off):" in text)
        assertTrue(text.toString(), "psp: PPSSPP: ppsspp-top (res=1440x816)" in text)
    }
}
