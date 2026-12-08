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
 * Um core no aparelho: um plugin APK (descoberto pela action [ICore.ACTION])
 * ou, na versão GitHub, um core baixado ([runtimeId]), que roda no serviço de
 * core do próprio app.
 */
data class CoreInfo(
    val packageName: String,
    val serviceName: String,
    val label: String,
    val console: String,
    val extensions: List<String>,
    val versionName: String?,
    /** Id do core baixado (ver [com.anyconsole.shell.store.CoreStore]); null nos plugins APK. */
    val runtimeId: String? = null,
    /**
     * App de fora que abre o jogo na tela dele ([ExternalApps]): sem serviço
     * de core, sem menu do jogo nem save state nosso. [serviceName] é a
     * activity que recebe o jogo.
     */
    val external: Boolean = false,
) {
    /** Fica salvo na biblioteca como o core de cada jogo. */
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
