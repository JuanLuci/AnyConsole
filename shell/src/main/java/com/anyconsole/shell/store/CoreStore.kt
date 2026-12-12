package com.anyconsole.shell.store

import android.content.Context
import com.anyconsole.shell.BuildConfig
import com.anyconsole.core.pkg.CoreManifest
import com.anyconsole.core.pkg.CorePackage
import com.anyconsole.core.pkg.PackageRejected
import com.anyconsole.shell.CoreInfo
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * Cores downloaded by the GitHub build: they run in the app's own core service
 * (`RuntimeCoreService`, process `:core`), with no extra APK. The Play build
 * doesn't download code (store policy) and uses the APK plugins.
 *
 * Folders, inside the app's files:
 * - `cores/<id>/`: the package (core.json, lib/, system/);
 * - `system/`: BIOS and system files, one folder for all cores;
 * - `saves/<id>/`: battery saves and core data.
 */
object CoreStore {

    /** The GitHub build downloads and runs cores; the Play one doesn't. */
    val enabled: Boolean get() = BuildConfig.RUNTIME_CORES

    /** Where the catalog lives (the packages sit next to it). */
    val catalogUrl: String get() = BuildConfig.CORE_CATALOG_URL

    const val RUNTIME_SERVICE = "com.anyconsole.shell.runtime.RuntimeCoreService"

    fun coresDir(context: Context) = CorePackage.coresDir(context.filesDir)
    fun systemDir(context: Context) = CorePackage.systemDir(context.filesDir)
    fun saveDir(context: Context, id: String) = CorePackage.saveDir(context.filesDir, id)

    fun installed(context: Context): List<CoreManifest> =
        if (enabled) CorePackage.installed(coresDir(context)) else emptyList()

    /** The downloaded cores as [CoreInfo], one per console. */
    fun coreInfos(context: Context): List<CoreInfo> = installed(context).flatMap { infos(context.packageName, it) }

    internal fun infos(packageName: String, m: CoreManifest): List<CoreInfo> = m.services.map { s ->
        CoreInfo(
            packageName = packageName,
            serviceName = RUNTIME_SERVICE,
            label = m.name,
            console = s.console,
            extensions = s.extensions,
            versionName = m.version,
            runtimeId = m.id,
        )
    }

    fun fetchCatalog(url: String = catalogUrl): CoreCatalog = CoreCatalog.parse(String(download(url) { _, _ -> }))

    /**
     * Downloads the package, checks the catalog's SHA-256 and installs it. [progress]
     * receives (downloaded, total); total is -1 if the server doesn't say.
     */
    fun install(
        context: Context,
        entry: CoreCatalog.Entry,
        url: String = catalogUrl,
        progress: (Long, Long) -> Unit = { _, _ -> },
    ): CoreManifest {
        val tmp = File(context.cacheDir, "core-${entry.id}-${System.nanoTime()}.zip")
        try {
            downloadTo(CoreCatalog.resolve(url, entry.file), tmp, entry.sha256, entry.size, progress)
            val m = CorePackage.install(tmp, coresDir(context))
            if (m.id != entry.id) {
                CorePackage.remove(coresDir(context), m.id)
                throw PackageRejected(PackageRejected.Reason.DAMAGED, "${entry.file} holds core ${m.id}, not ${entry.id}")
            }
            return m
        } finally {
            tmp.delete()
        }
    }

    fun remove(context: Context, id: String) = CorePackage.remove(coresDir(context), id)

    /** Downloads to [out] checking the hash; a wrong file is deleted. */
    fun downloadTo(url: String, out: File, sha256: String, expectedSize: Long, progress: (Long, Long) -> Unit) {
        val digest = MessageDigest.getInstance("SHA-256")
        open(url).use { (input, length) ->
            val total = if (length >= 0) length else expectedSize
            out.outputStream().use { o ->
                val buf = ByteArray(64 * 1024)
                var done = 0L
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    digest.update(buf, 0, n)
                    o.write(buf, 0, n)
                    done += n
                    progress(done, total)
                }
            }
        }
        val got = digest.digest().joinToString("") { "%02x".format(it) }
        if (got != sha256.lowercase()) {
            out.delete()
            throw ChecksumMismatch("sha256 $got, expected $sha256")
        }
    }

    private fun download(url: String, progress: (Long, Long) -> Unit): ByteArray = open(url).use { (input, _) ->
        input.readBytes().also { progress(it.size.toLong(), it.size.toLong()) }
    }

    /** HTTP error response (404: the catalog hasn't been published yet). */
    class HttpError(val code: Int, url: String) : IOException("HTTP $code at $url")

    /** The download isn't the file the catalog names (cut short, or changed on the way). */
    class ChecksumMismatch(detail: String) : IOException(detail)

    private class Opened(val input: java.io.InputStream, val length: Long, val close: () -> Unit) : AutoCloseable {
        operator fun component1() = input
        operator fun component2() = length
        override fun close() = close.invoke()
    }

    private fun open(url: String): Opened {
        val c = URL(url).openConnection()
        c.connectTimeout = 15_000
        c.readTimeout = 30_000
        if (c is HttpURLConnection) {
            c.instanceFollowRedirects = true
            val code = c.responseCode
            if (code !in 200..299) {
                c.disconnect()
                throw HttpError(code, url)
            }
        }
        val input = c.getInputStream()
        return Opened(input, c.contentLengthLong) {
            input.close()
            (c as? HttpURLConnection)?.disconnect()
        }
    }
}
