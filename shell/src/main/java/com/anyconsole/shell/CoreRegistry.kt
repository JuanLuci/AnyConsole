package com.anyconsole.shell

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import com.anyconsole.core.ICore
import com.anyconsole.shell.store.CoreStore

/**
 * A core on the device: an APK plugin (discovered through the [ICore.ACTION] action)
 * or, in the GitHub build, a downloaded core ([runtimeId]), which runs in the app's
 * own core service.
 */
data class CoreInfo(
    val packageName: String,
    val serviceName: String,
    val label: String,
    val console: String,
    val extensions: List<String>,
    val versionName: String?,
    /** Id of the downloaded core (see [com.anyconsole.shell.store.CoreStore]); null for APK plugins. */
    val runtimeId: String? = null,
    /**
     * Outside app that opens the game on its own screen ([ExternalApps]): no core
     * service, no game menu and none of our save states. [serviceName] is the
     * activity that receives the game.
     */
    val external: Boolean = false,
) {
    /** Saved in the library as each game's core. */
    val id: String get() = if (runtimeId != null) "runtime/$runtimeId/$console" else "$packageName/$serviceName"
    val component: ComponentName get() = ComponentName(packageName, serviceName)
}

object CoreRegistry {

    fun query(context: Context): List<CoreInfo> {
        val pm = context.packageManager
        val intent = Intent(ICore.ACTION)
        val resolved = if (Build.VERSION.SDK_INT >= 33) {
            pm.queryIntentServices(
                intent,
                PackageManager.ResolveInfoFlags.of(PackageManager.GET_META_DATA.toLong()),
            )
        } else {
            @Suppress("DEPRECATION")
            pm.queryIntentServices(intent, PackageManager.GET_META_DATA)
        }
        return resolved
            .mapNotNull { it.serviceInfo }
            .filter { it.exported }
            .map { toCoreInfo(pm, it) }
            // build, like the external Switch apps (docs/contexto.md).
            .filter { it.console != ExternalApps.SWITCH || ExternalApps.enabled }
            .plus(CoreStore.coreInfos(context))
            .plus(ExternalApps.query(context))
            .sortedWith(compareBy({ it.console }, { it.label }))
    }

    private fun toCoreInfo(pm: PackageManager, si: ServiceInfo): CoreInfo {
        val meta = si.metaData
        return CoreInfo(
            packageName = si.packageName,
            serviceName = si.name,
            label = si.loadLabel(pm).toString(),
            console = meta?.getString(ICore.META_CONSOLE) ?: "?",
            extensions = meta?.getString(ICore.META_EXTENSIONS)
                ?.split(',')
                ?.map { it.trim().lowercase() }
                ?.filter { it.isNotEmpty() }
                .orEmpty(),
            versionName = versionName(pm, si.packageName),
        )
    }

    internal fun versionName(pm: PackageManager, packageName: String): String? = try {
        if (Build.VERSION.SDK_INT >= 33) {
            pm.getPackageInfo(packageName, PackageManager.PackageInfoFlags.of(0)).versionName
        } else {
            @Suppress("DEPRECATION")
            pm.getPackageInfo(packageName, 0).versionName
        }
    } catch (e: PackageManager.NameNotFoundException) {
        null
    }
}
