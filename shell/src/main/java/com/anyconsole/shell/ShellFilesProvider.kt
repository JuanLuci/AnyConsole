package com.anyconsole.shell

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import com.anyconsole.core.AppFilesProvider
import com.anyconsole.core.CoreFilesBridge
import com.anyconsole.core.ICore
import com.anyconsole.shell.settings.AppLanguage
import java.io.File
import java.io.FileNotFoundException

/**
 * AnyConsole's storage in Android's Files app (like Termux): a `games`
 * folder for copying games into the app, which then come in through
 * "Add" > library Folder, and the "Core apps" folder with each plugin's
 * files (BIOS in `system`, `saves`), read through its [CoreFilesBridge].
 * That way the picker shows a single location, not one per core.
 *
 * Ids: the [AppFilesProvider] ones for the shell's files ("app/..."), and
 * "plugins", "plugins/<package>", "plugins/<package>/<path>" for the plugins.
 */
class ShellFilesProvider : AppFilesProvider() {
    override val folders = listOf("games")

    override fun summary(context: Context): String = AppLanguage.localized(context).getString(R.string.files_summary)

    // With both builds installed, the picker would show two "AnyConsole".
    override fun title(context: Context): String =
        super.title(context) + if (BuildConfig.FLAVOR == "github") " (GitHub)" else ""

    // ---- Virtual tree of the plugins ----

    private data class PluginRef(val pkg: String, val bridgeId: String)

    /** "plugins/<package>/x" -> package and the plugin-side id ("app/x"); null if not a plugin's. */
    private fun pluginRef(id: String): PluginRef? {
        if (!id.startsWith("$PLUGINS/")) return null
        val rest = id.removePrefix("$PLUGINS/")
        val pkg = rest.substringBefore('/')
        if (pkg.isEmpty() || pkg !in plugins()) throw FileNotFoundException("core not found: $pkg")
        val path = rest.substringAfter('/', "")
        return PluginRef(pkg, if (path.isEmpty()) ROOT_ID else "$ROOT_ID/$path")
    }

    private fun shellId(pkg: String, bridgeId: String) =
        if (bridgeId == ROOT_ID) "$PLUGINS/$pkg" else "$PLUGINS/$pkg/" + bridgeId.removePrefix("$ROOT_ID/")

    private fun bridgeUri(pkg: String, bridgeId: String, children: Boolean = false): Uri =
        Uri.Builder().scheme("content").authority(CoreFilesBridge.authority(pkg)).path(bridgeId)
            .apply { if (children) appendQueryParameter("children", "1") }.build()

    /** Package -> name, of the installed core plugins that have the file bridge. */
    private fun plugins(): Map<String, String> {
        val pm = requireContext().packageManager
        @Suppress("DEPRECATION")
        val services = pm.queryIntentServices(Intent(ICore.ACTION), PackageManager.GET_META_DATA)
        return services.map { it.serviceInfo.packageName }.distinct()
            .filter { it != requireContext().packageName && pm.resolveContentProvider(CoreFilesBridge.authority(it), 0) != null }
            .associateWith { pkg ->
                runCatching { pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString() }.getOrDefault(pkg)
                    .removePrefix("AnyConsole ")
            }
    }

    private fun resolver() = requireContext().contentResolver

    private fun notifyDir(id: String) =
        resolver().notifyChange(DocumentsContract.buildChildDocumentsUri(authority, id), null)

    private fun addFolder(c: MatrixCursor, id: String, name: String, flags: Int) {
        c.newRow().apply {
            add(Document.COLUMN_DOCUMENT_ID, id)
            add(Document.COLUMN_DISPLAY_NAME, name)
            add(Document.COLUMN_MIME_TYPE, Document.MIME_TYPE_DIR)
            add(Document.COLUMN_SIZE, null)
            add(Document.COLUMN_LAST_MODIFIED, null)
            add(Document.COLUMN_FLAGS, flags)
        }
    }

    /** Rows from [pkg]'s [CoreFilesBridge] become rows of this provider. */
    private fun copyRows(pkg: String, from: Cursor, to: MatrixCursor) {
        val names = plugins()
        from.use {
            while (it.moveToNext()) {
                val bridgeId = it.getString(0)
                val name = it.getString(1)
                val dir = it.getInt(2) == 1
                val writable = it.getInt(5) == 1
                var flags = 0
                if (writable) {
                    flags = if (dir) Document.FLAG_DIR_SUPPORTS_CREATE else Document.FLAG_SUPPORTS_WRITE
                    if (bridgeId != ROOT_ID) flags = flags or Document.FLAG_SUPPORTS_DELETE or Document.FLAG_SUPPORTS_RENAME
                }
                to.newRow().apply {
                    add(Document.COLUMN_DOCUMENT_ID, shellId(pkg, bridgeId))
                    add(Document.COLUMN_DISPLAY_NAME, if (bridgeId == ROOT_ID) names[pkg] ?: pkg else name)
                    add(Document.COLUMN_MIME_TYPE, if (dir) Document.MIME_TYPE_DIR else mimeOf(File(name)))
                    add(Document.COLUMN_SIZE, if (dir) null else it.getLong(3))
                    add(Document.COLUMN_LAST_MODIFIED, it.getLong(4))
                    add(Document.COLUMN_FLAGS, flags)
                }
            }
        }
    }

    private fun bridgeQuery(ref: PluginRef, children: Boolean): Cursor = try {
        resolver().query(bridgeUri(ref.pkg, ref.bridgeId, children), null, null, null, null)
    } catch (e: SecurityException) {
        null
    } ?: throw FileNotFoundException("the core ${ref.pkg} did not answer")

    private fun bridgeCall(ref: PluginRef, method: String, extras: Bundle): String = try {
        resolver().call(Uri.parse("content://" + CoreFilesBridge.authority(ref.pkg)), method, ref.bridgeId, extras)
            ?.getString(CoreFilesBridge.EXTRA_ID)
    } catch (e: Exception) {
        throw FileNotFoundException(e.message)
    } ?: throw FileNotFoundException("the core ${ref.pkg} did not answer")

    // ---- DocumentsProvider ----

    override fun queryDocument(documentId: String, projection: Array<out String>?): Cursor {
        val c = MatrixCursor(projection ?: DOC_COLUMNS)
        if (documentId == PLUGINS) {
            addFolder(c, PLUGINS, requireContext().getString(R.string.files_core_apps), 0)
            return c
        }
        val ref = pluginRef(documentId) ?: return super.queryDocument(documentId, projection)
        copyRows(ref.pkg, bridgeQuery(ref, children = false), c)
        return c
    }

    override fun queryChildDocuments(parentDocumentId: String, projection: Array<out String>?, sortOrder: String?): Cursor {
        val c = MatrixCursor(projection ?: DOC_COLUMNS)
        when {
            parentDocumentId == ROOT_ID -> {
                // The shell's files and the plugins folder.
                super.queryChildDocuments(parentDocumentId, projection, sortOrder).use { local ->
                    while (local.moveToNext()) c.addRow(Array(local.columnCount) { i -> cell(local, i) })
                }
                if (plugins().isNotEmpty()) addFolder(c, PLUGINS, requireContext().getString(R.string.files_core_apps), 0)
            }
            parentDocumentId == PLUGINS -> for ((pkg, name) in plugins().entries.sortedBy { it.value.lowercase() }) {
                addFolder(c, "$PLUGINS/$pkg", name, Document.FLAG_DIR_SUPPORTS_CREATE)
            }
            else -> {
                val ref = pluginRef(parentDocumentId) ?: return super.queryChildDocuments(parentDocumentId, projection, sortOrder)
                copyRows(ref.pkg, bridgeQuery(ref, children = true), c)
            }
        }
        c.setNotificationUri(resolver(), DocumentsContract.buildChildDocumentsUri(authority, parentDocumentId))
        return c
    }

    private fun cell(c: Cursor, i: Int): Any? = when (c.getType(i)) {
        Cursor.FIELD_TYPE_NULL -> null
        Cursor.FIELD_TYPE_INTEGER -> c.getLong(i)
        Cursor.FIELD_TYPE_FLOAT -> c.getDouble(i)
        Cursor.FIELD_TYPE_BLOB -> c.getBlob(i)
        else -> c.getString(i)
    }

    override fun openDocument(documentId: String, mode: String, signal: CancellationSignal?): ParcelFileDescriptor {
        val ref = pluginRef(documentId) ?: return super.openDocument(documentId, mode, signal)
        return try {
            resolver().openFileDescriptor(bridgeUri(ref.pkg, ref.bridgeId), mode, signal)
        } catch (e: SecurityException) {
            null
        } ?: throw FileNotFoundException("the core ${ref.pkg} did not open $documentId")
    }

    override fun createDocument(parentDocumentId: String, mimeType: String, displayName: String): String {
        if (parentDocumentId == PLUGINS) throw FileNotFoundException("create inside a core's folder")
        val ref = pluginRef(parentDocumentId) ?: return super.createDocument(parentDocumentId, mimeType, displayName)
        val extras = Bundle().apply {
            putString(CoreFilesBridge.EXTRA_NAME, displayName)
            putBoolean(CoreFilesBridge.EXTRA_DIR, mimeType == Document.MIME_TYPE_DIR)
        }
        val id = shellId(ref.pkg, bridgeCall(ref, CoreFilesBridge.CREATE, extras))
        notifyDir(parentDocumentId)
        return id
    }

    override fun deleteDocument(documentId: String) {
        val ref = pluginRef(documentId) ?: return super.deleteDocument(documentId)
        bridgeCall(ref, CoreFilesBridge.DELETE, Bundle())
        notifyDir(documentId.substringBeforeLast('/'))
    }

    override fun renameDocument(documentId: String, displayName: String): String {
        val ref = pluginRef(documentId) ?: return super.renameDocument(documentId, displayName)
        val extras = Bundle().apply { putString(CoreFilesBridge.EXTRA_NAME, displayName) }
        val id = shellId(ref.pkg, bridgeCall(ref, CoreFilesBridge.RENAME, extras))
        notifyDir(documentId.substringBeforeLast('/'))
        return id
    }

    override fun isChildDocument(parentDocumentId: String, documentId: String): Boolean =
        if (documentId == PLUGINS || documentId.startsWith("$PLUGINS/")) {
            parentDocumentId == ROOT_ID || documentId.startsWith("$parentDocumentId/")
        } else {
            super.isChildDocument(parentDocumentId, documentId)
        }

    override fun getDocumentType(documentId: String): String {
        if (documentId == PLUGINS) return Document.MIME_TYPE_DIR
        if (pluginRef(documentId) == null) return super.getDocumentType(documentId)
        queryDocument(documentId, null).use {
            if (!it.moveToFirst()) throw FileNotFoundException(documentId)
            return it.getString(it.getColumnIndexOrThrow(Document.COLUMN_MIME_TYPE))
        }
    }

    companion object {
        /** Id of the virtual folder with the plugins. */
        const val PLUGINS = "plugins"
    }
}
