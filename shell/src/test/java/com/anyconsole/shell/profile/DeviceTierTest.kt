package com.anyconsole.shell.profile

import org.junit.Assert.assertEquals
import org.junit.Test

class DeviceTierTest {

    private val gib = 1L shl 30

    private fun device(chip: String, ramGib: Double) =
        DeviceInfo(socManufacturer = "", socModel = chip, totalRamBytes = (ramGib * gib).toLong(), androidSdk = 34)

    @Test
    fun unknownChipGoesByRam() {
        // Sizes as Android reports them: a bit under the marketed 3, 4, 6, 8, 12 and 16 GB.
        assertEquals(DeviceTier.LOW, DeviceTiers.of(device("", 2.7)))
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("", 3.6)))
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("X9000", 5.5)))
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("X9000", 7.4)))
        // Lots of RAM says little about the GPU: only the chip list gives HIGH or TOP.
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("X9000", 11.2)))
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("X9000", 15.0)))
    }

    @Test
    fun unknownRamNeverFails() {
        assertEquals(DeviceTier.LOW, DeviceTiers.of(device("", 0.0)))
        assertEquals(DeviceTier.LOW, DeviceTiers.of(DeviceInfo("", "", -1, 29)))
    }

    @Test
    fun knownChipsHaveTheirTier() {
        assertEquals(DeviceTier.TOP, DeviceTiers.of(device("SM8650", 7.4)))
        assertEquals(DeviceTier.TOP, DeviceTiers.of(device("mt6989", 11.2)))
        assertEquals(DeviceTier.HIGH, DeviceTiers.of(device(" SM8550 ", 11.2)))
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("kona", 7.4)))
        // RAM would say MID, the chip knows better.
        assertEquals(DeviceTier.LOW, DeviceTiers.of(device("SM6225", 11.2)))
    }

    @Test
    fun partNumbersWithASuffixAreKnown() {
        assertEquals(DeviceTier.HIGH, DeviceTiers.of(device("SM8550P", 7.4)))
        assertEquals(DeviceTier.HIGH, DeviceTiers.of(device("SM8550-AB", 7.4)))
        assertEquals(DeviceTier.HIGH, DeviceTiers.of(device("sm8550p-ac", 7.4)))
        assertEquals(DeviceTier.TOP, DeviceTiers.of(device("MT6989Z", 7.4)))
        // Another number, or junk after it: unknown, so by RAM.
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("SM85501", 11.2)))
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("SM8550PP", 11.2)))
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("SM8550-ABC", 11.2)))
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("XSM8550", 11.2)))
        // Board names only match exactly.
        assertEquals(DeviceTier.MID, DeviceTiers.of(device("konap", 11.2)))
    }

    @Test
    fun littleRamHoldsBackAFastChip() {
        assertEquals(DeviceTier.LOW, DeviceTiers.of(device("SM8650", 2.7)))
    }

    @Test
    fun boardNameIsTheFallbackForTheChip() {
        // Below Android 12 there is no SOC_MODEL.
        assertEquals("kona", DeviceInfo.of(30, null, null, "kona", 8 * gib).socModel)
        // Phones that leave it unknown.
        assertEquals("lahaina", DeviceInfo.of(31, "unknown", "unknown", "lahaina", 8 * gib).socModel)
        assertEquals("", DeviceInfo.of(31, "unknown", "unknown", "unknown", 8 * gib).socModel)
        val info = DeviceInfo.of(34, " QTI ", "SM8550", "kalama", -5)
        assertEquals(DeviceInfo("QTI", "SM8550", 0, 34), info)
    }
}
