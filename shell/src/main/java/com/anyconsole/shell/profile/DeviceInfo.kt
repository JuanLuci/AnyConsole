package com.anyconsole.shell.profile

/**
 * What the device profiles look at. Plain values, so the tier and the rules can be
 * tested without a phone; [readDeviceInfo] fills it from Android.
 */
data class DeviceInfo(
    /** Who made the chip ("QTI", "Mediatek"), or empty when unknown. */
    val socManufacturer: String,
    /** The chip ("SM8550", "MT6989"; a board name such as "kona" below Android 12), or empty. */
    val socModel: String,
    /** Total RAM as Android reports it (a bit less than the number on the box), or 0. */
    val totalRamBytes: Long,
    /** Android API level. */
    val androidSdk: Int,
) {
    companion object {
        /**
         * Picks the chip fields. Android 12 (API 31) added SOC_MODEL; before it, or when the
         * phone leaves it as "unknown", the board name is the best hint: Qualcomm names its
         * boards after the chip (kona is the SM8250).
         */
        fun of(
            androidSdk: Int,
            socManufacturer: String?,
            socModel: String?,
            board: String?,
            totalRamBytes: Long,
        ): DeviceInfo = DeviceInfo(
            socManufacturer = known(socManufacturer),
            socModel = known(socModel).ifEmpty { known(board) },
            totalRamBytes = totalRamBytes.coerceAtLeast(0),
            androidSdk = androidSdk,
        )

        private fun known(value: String?): String =
            value?.trim()?.takeUnless { it.equals("unknown", ignoreCase = true) }.orEmpty()
    }
}

/** How much a device can take, weakest first. */
enum class DeviceTier { LOW, MID, HIGH, TOP }

object DeviceTiers {

    private const val GIB = 1L shl 30

    /**
     * Chips we know, by SOC_MODEL (or board name, lowercase). Anything else is judged by
     * its RAM. Kept short and on the cautious side: a chip in the wrong tier costs speed.
     */
    private val KNOWN: Map<String, DeviceTier> = buildMap {
        // Snapdragon 8 Elite Gen 5, 8 Elite, 8 Gen 3; Dimensity 9400, 9300.
        for (c in listOf("sm8850", "sm8750", "sm8650", "mt6991", "mt6989")) put(c, DeviceTier.TOP)
        // Snapdragon 8s Gen 3, 8 Gen 2, 8+ Gen 1, 8 Gen 1; Dimensity 9200, 9000.
        for (c in listOf("sm8635", "sm8550", "sm8475", "sm8450", "mt6985", "mt6983")) put(c, DeviceTier.HIGH)
        // Snapdragon 888, 865, 855 (and their board names), 7+ Gen 3, 7 Gen 3, 7+ Gen 2, 778G, 765G.
        for (c in listOf(
            "sm8350", "lahaina", "sm8250", "kona", "sm8150", "msmnile",
            "sm7675", "sm7550", "sm7475", "sm7325", "sm7250", "lito",
        )) put(c, DeviceTier.MID)
        // Snapdragon 695, 680.
        for (c in listOf("sm6375", "sm6225")) put(c, DeviceTier.LOW)
    }

    /** Never fails: an unknown chip or unknown RAM still gets a tier. */
    fun of(device: DeviceInfo): DeviceTier {
        val ram = byRam(device.totalRamBytes)
        val chip = KNOWN[device.socModel.trim().lowercase()] ?: return ram
        // A fast chip with little memory still runs out of it.
        return if (ram == DeviceTier.LOW) DeviceTier.LOW else chip
    }

    /** RAM alone never gives TOP: plenty of memory says little about the GPU. */
    fun byRam(totalRamBytes: Long): DeviceTier = when {
        // Thresholds sit below the marketed sizes, which Android reports a bit short.
        totalRamBytes < 3 * GIB + GIB / 2 -> DeviceTier.LOW
        totalRamBytes < 9 * GIB -> DeviceTier.MID
        else -> DeviceTier.HIGH
    }
}
