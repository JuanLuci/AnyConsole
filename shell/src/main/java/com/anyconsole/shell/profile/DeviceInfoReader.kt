package com.anyconsole.shell.profile

import android.app.ActivityManager
import android.content.Context
import android.os.Build

/** Reads [DeviceInfo] from the phone. */
fun readDeviceInfo(context: Context): DeviceInfo = readDevice(context).info

/** What Android reports, as it is. The only part of this package that needs Android. */
fun readDevice(context: Context): DeviceReading {
    val memory = ActivityManager.MemoryInfo()
    context.getSystemService(ActivityManager::class.java)?.getMemoryInfo(memory)
    // SOC_* don't exist below Android 12: reading them there would throw.
    val sdk = Build.VERSION.SDK_INT
    return DeviceReading(
        androidSdk = sdk,
        socManufacturer = if (sdk >= Build.VERSION_CODES.S) Build.SOC_MANUFACTURER else null,
        socModel = if (sdk >= Build.VERSION_CODES.S) Build.SOC_MODEL else null,
        board = Build.BOARD,
        totalRamBytes = memory.totalMem,
    )
}

/** Reads the rules shipped in the assets; null if they can't be read (no options then). */
fun readProfileRules(context: Context): String? =
    runCatching { context.assets.open(ProfileRule.ASSET).bufferedReader().use { it.readText() } }.getOrNull()
