package com.anyconsole.shell.report

import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.content.FileProvider
import com.anyconsole.shell.BuildConfig
import com.anyconsole.shell.CoreRegistry
import com.anyconsole.shell.profile.ProfileCores
import com.anyconsole.shell.profile.ProfileReport
import com.anyconsole.shell.profile.ProfileRule
import com.anyconsole.shell.profile.ReportCore
import com.anyconsole.shell.profile.readDevice
import com.anyconsole.shell.profile.readProfileRules
import com.anyconsole.shell.settings.AppSettings
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.TimeUnit

/**
 * "Report a problem": one text file with what a tester's report needs (app and device,
 * installed cores, the app's own recent log) handed to the share sheet, so the tester
 * sends it however they like (chat, e-mail, a GitHub issue). Nothing leaves the phone on its own.
 *
 * The log is `logcat` as the app itself may read it (its own processes only, the shell and the
 * `:core` process of the GitHub build), which is where the game's and the netplay's counters go.
 */
object ProblemReport {

    /** Last lines of the log asked from `logcat`, and the most of them kept (the share sheet has a size limit). */
    private const val LOG_LINES = 4000
    private const val LOG_MAX_CHARS = 400_000

    /** The text of the report: [header] and then the log. Slow (it runs `logcat`): not on the main thread. */
    fun text(context: Context): String = header(context) + "\n--- log ---\n" + recentLog()

    /** What a report needs to know about the app and the device, without the log. */
    fun header(context: Context): String = buildString {
        val now = SimpleDateFormat("yyyy-MM-dd HH:mm:ss Z", Locale.US).format(Date())
        appendLine("AnyConsole report, $now")
        appendLine("app: ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE}), flavor ${BuildConfig.FLAVOR}, ${BuildConfig.BUILD_TYPE}")
        appendLine("device: ${Build.MANUFACTURER} ${Build.MODEL} (${Build.DEVICE}), Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
        appendLine("abis: ${Build.SUPPORTED_ABIS.joinToString()}")
        appendLine("cores:")
        val cores = runCatching { CoreRegistry.query(context) }.getOrDefault(emptyList())
        if (cores.isEmpty()) appendLine("  (none)")
        for (c in cores) appendLine("  ${c.console}: ${c.label} ${c.versionName ?: "?"}")
        // Device tier, the raw chip values and the rules each core gets (docs/device-profiles.md).
        val profile = runCatching {
            ProfileReport.text(
                enabled = AppSettings(context).autoProfile,
                device = readDevice(context),
                rules = ProfileRule.parse(readProfileRules(context)),
                cores = cores.map { ReportCore(it.label, it.console, ProfileCores.id(it.runtimeId, it.packageName)) },
            )
        }
        append(profile.getOrElse { "device profile: (could not read: ${it.message})\n" })
    }

    private fun recentLog(): String {
        val process = runCatching {
            ProcessBuilder("logcat", "-d", "-v", "time", "-t", LOG_LINES.toString()).redirectErrorStream(true).start()
        }.getOrElse { return "(could not read the log: ${it.message})" }
        // `logcat -d` ends by itself; the deadline only caps a log that keeps coming.
        val out = StringBuilder()
        val done = runCatching {
            process.inputStream.bufferedReader().use { r ->
                val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10)
                var line = r.readLine()
                while (line != null && System.nanoTime() < deadline) {
                    out.append(line).append('\n')
                    line = r.readLine()
                }
            }
        }
        process.destroy()
        if (done.isFailure && out.isEmpty()) return "(could not read the log: ${done.exceptionOrNull()?.message})"
        // Keep the end: the newest lines are the ones about the problem.
        return if (out.length > LOG_MAX_CHARS) out.substring(out.length - LOG_MAX_CHARS) else out.toString()
    }

    /** Writes the report in the cache (a fresh file each time) and returns it. Not on the main thread. */
    fun write(context: Context): File {
        val dir = File(context.cacheDir, "reports").apply { mkdirs() }
        dir.listFiles()?.forEach { it.delete() }
        val stamp = SimpleDateFormat("yyyyMMdd-HHmm", Locale.US).format(Date())
        return File(dir, "AnyConsole-report-$stamp.txt").apply { writeText(text(context)) }
    }

    /** Opens the share sheet with [file] (from [write]). */
    fun share(context: Context, file: File, chooserTitle: String) {
        val uri = FileProvider.getUriForFile(context, context.packageName + ".reports", file)
        val send = Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_STREAM, uri)
            .putExtra(Intent.EXTRA_SUBJECT, file.name)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        context.startActivity(Intent.createChooser(send, chooserTitle).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}
