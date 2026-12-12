package com.anyconsole.shell.library

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.util.Log
import com.anyconsole.core.AppFilesProvider
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.CoreRegistry
import com.anyconsole.shell.R
import com.anyconsole.shell.errors.Failure
import com.anyconsole.shell.errors.text
import com.anyconsole.shell.settings.AppLanguage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileInputStream
import java.io.InputStream

/**
 * The library's "Add": loose files or a whole folder, and in
 * either case:
 * - games go into the library (the files stay where they are);
 * - BIOS files ([Bios]) go to the `system` folder of the console's cores;
 * - a GPU driver .zip ([GpuDriverVault]) is stored and put in use;
 * - .zip, .7z and .rar ([Archives]) get their games extracted to the app's `games` folder
 *   (the core reads the uncompressed game) and their BIOS files installed. A DOS .zip
 *   goes in whole, since DOSBox opens it compressed.
 *
 * Runs off the UI thread and survives screen rotation: a PS2 .7z takes
 * minutes to extract. The UI listens to [events] and shows [progress].
 */
class Importer private constructor(context: Context) {

    private val app = context.applicationContext

    /** For messages: the application's context in the language chosen in the app. */
    private val strings get() = AppLanguage.localized(app)
    private val library = GameLibrary.get(app)
    private val drivers = GpuDriverVault.get(app)
    private val watched = WatchedFolders.get(app)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val queue = Mutex()

    /** The watched folders were already scanned since the app started. */
    @Volatile
    private var rescanned = false

    sealed interface Event {
        data class Message(val text: String) : Event

        /** New game in the library: the UI can select it. */
        data class Added(val game: Game) : Event

        /** More than one core opens the game: the user picks. */
        data class Choose(val uri: Uri, val fileName: String, val extras: List<Uri>, val candidates: List<CoreInfo>) : Event
    }

    private val _events = MutableSharedFlow<Event>(extraBufferCapacity = 64)
    val events: SharedFlow<Event> = _events.asSharedFlow()

    /** Extraction in progress: file name and bytes done/total. */
    data class Progress(val name: String, val done: Long, val total: Long)

    private val _progress = MutableStateFlow<Progress?>(null)
    val progress: StateFlow<Progress?> = _progress.asStateFlow()

    /** What an "Add" collected, to report all at once at the end. */
    private class Batch(
        /** Files picked one by one: asks for the core when there is more than one. */
        val ask: Boolean,
        /**
         * Rescan of a watched folder, which nobody asked for: only plain game files,
         * no archives, BIOS or GPU drivers, and only games new to the library.
         */
        val quiet: Boolean = false,
        /** Files a quiet rescan already found not to be games; empty reads them all again. */
        val checked: Map<String, FolderWatch.Checked> = emptyMap(),
    ) {
        /** Quiet rescan: every file it listed, and what it learned about them. */
        val seen = HashSet<String>()
        val learned = HashMap<String, FolderWatch.Checked>()
        val added = ArrayList<Game>()
        val existing = HashSet<String>()
        val notes = ArrayList<String>()
        val choose = ArrayList<Event.Choose>()
    }

    // ---- Entry points ----

    fun importFiles(uris: List<Uri>) {
        if (uris.isEmpty()) return
        scope.launch {
            queue.withLock {
                Staging.clearLeftovers(File(app.filesDir, "games"))
                val batch = Batch(ask = true)
                runStep { addFiles(uris, CoreRegistry.query(app), batch) }
                finish(batch, folder = false)
            }
        }
    }

    fun importFolder(tree: Uri) {
        // The folder's permission covers the files inside it, also after a restart.
        val kept = runCatching { app.contentResolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }.isSuccess
        scope.launch {
            queue.withLock {
                // Watched from now on: games copied there later are found by [rescan].
                if (kept) watched.add(tree.toString(), DocumentTree.name(app.contentResolver, tree) ?: fallbackName(tree))
                Staging.clearLeftovers(File(app.filesDir, "games"))
                emit(Event.Message(strings.getString(R.string.toast_folder_scanning)))
                val batch = Batch(ask = false)
                runStep { addFolder(tree, CoreRegistry.query(app), batch) }
                finish(batch, folder = true)
            }
        }
    }

    /** [rescan], at most once per app start. */
    fun rescanOnStart() {
        if (rescanned) return
        rescanned = true
        rescan(announceNothing = false)
    }

    /**
     * Looks for new games in the watched folders ([WatchedFolders]). Says
     * something only when it adds games, or, with [announceNothing] ("Scan now"),
     * also when there was nothing new. A folder that is gone or lost its
     * permission is skipped and marked.
     */
    fun rescan(announceNothing: Boolean) {
        scope.launch {
            queue.withLock {
                val folders = watched.folders.value
                if (folders.isEmpty()) return@withLock
                val cores = CoreRegistry.query(app)
                // "Scan now" looks at everything again.
                val batch = Batch(ask = false, quiet = true, checked = if (announceNothing) emptyMap() else watched.checked)
                for (f in folders) {
                    val tree = Uri.parse(f.uri)
                    val readable = hasReadPermission(tree) && DocumentTree.name(app.contentResolver, tree) != null
                    watched.setMissing(f.uri, !readable)
                    if (!readable) continue
                    try {
                        addFolder(tree, cores, batch)
                    } catch (e: Exception) {
                        Log.w(TAG, "Rescan ${f.uri}", e)
                    }
                }
                watched.setChecked(batch.seen, batch.learned)
                val new = batch.added.filter { it.id !in batch.existing }
                when {
                    new.isEmpty() -> if (announceNothing) emit(Event.Message(strings.getString(R.string.folders_nothing_new)))
                    new.size == 1 -> emit(Event.Message(strings.getString(R.string.toast_added, new.single().title)))
                    else -> emit(Event.Message(strings.getString(R.string.toast_folder_added, new.size)))
                }
            }
        }
    }

    // ---- Loose files ----

    private suspend fun addFiles(uris: List<Uri>, cores: List<CoreInfo>, batch: Batch) {
        val plain = ArrayList<Uri>()
        val names = HashMap<Uri, String>()
        for (uri in uris) {
            val name = library.displayName(uri)
            names[uri] = name
            val size = sizeOf(uri)
            when {
                isDriverZip(uri, name) -> addDriver(name, batch) { app.contentResolver.openInputStream(uri) }
                Archives.isArchive(name) && !Bios.isNamed(name) && !keepsWhole(uri, name, cores) -> runStep { addArchive(uri, name, cores, batch) }
                Bios.isCandidate(name, size) && installIfBios(name, size, batch) { app.contentResolver.openInputStream(uri) } -> Unit
                else -> plain += uri
            }
        }
        if (plain.isEmpty()) return
        val groups = GameFiles.group(plain, { names.getValue(it) }, { library.readSheet(it) })
        for (g in groups) {
            val name = names.getValue(g.main)
            if (g.missing.isNotEmpty()) batch.notes += strings.getString(R.string.toast_missing_files, name, g.missing.joinToString(", "))
            addGame(g.main, name, g.extras, cores, batch)
        }
    }

    // ---- Folder ----

    private suspend fun addFolder(tree: Uri, cores: List<CoreInfo>, batch: Batch) {
        val resolver = app.contentResolver
        val folders = FolderScan.folders(DocumentTree.root(tree)) { DocumentTree.list(resolver, tree, it) }
        for (files in folders) {
            if (batch.quiet) {
                addQuietly(files, cores, batch)
                continue
            }
            val rest = ArrayList<FolderScan.Entry<Uri>>()
            for (f in files) {
                when {
                    isDriverZip(f.ref, f.name) -> addDriver(f.name, batch) { resolver.openInputStream(f.ref) }
                    Archives.isArchive(f.name) && !Bios.isNamed(f.name) && !keepsWhole(f.ref, f.name, cores) -> runStep { addArchive(f.ref, f.name, cores, batch) }
                    Bios.isCandidate(f.name, f.size) && installIfBios(f.name, f.size, batch) { resolver.openInputStream(f.ref) } -> Unit
                    else -> rest += f
                }
            }
            val games = FolderScan.games(
                rest,
                opens = { name -> opens(name, cores) },
                knownConsole = { library.sniffConsole(it.ref, it.name) != null },
                read = { library.readSheet(it) },
            )
            for (g in games) addGame(g.main.ref, g.main.name, g.extras.map { it.ref }, cores, batch)
        }
    }

    /**
     * One folder's [files] in a quiet rescan: only plain game files new to the
     * library. Archives and drivers fall out in [FolderScan.games], since no core
     * opens their extension here; what needs reading is up to [FolderWatch.quietScan].
     */
    private suspend fun addQuietly(files: List<FolderScan.Entry<Uri>>, cores: List<CoreInfo>, batch: Batch) {
        val resolver = app.contentResolver
        val inLibrary = library.games.value
        val known = HashSet<String>()
        for (g in inLibrary) {
            known += FolderWatch.documentKey(g.id)
            g.extras.mapTo(known) { FolderWatch.documentKey(it.toString()) }
        }
        val removed = watched.removed
        removed.mapTo(known, FolderWatch::documentKey)
        files.mapTo(batch.seen) { FolderWatch.documentKey(it.ref.toString()) }
        val found = FolderWatch.quietScan(
            files,
            key = { FolderWatch.documentKey(it.toString()) },
            known = known,
            checked = batch.checked,
            opens = { name -> opens(name, cores) },
            isBios = { f -> readBios(f.name, f.size) { resolver.openInputStream(f.ref) } != null },
            knownConsole = { library.sniffConsole(it.ref, it.name) != null },
            read = { library.readSheet(it) },
        )
        batch.learned += found.learned
        val keep = FolderWatch.fresh(found.games.map { it.main.ref.toString() }, inLibrary.map { it.id }, removed).toSet()
        for (g in found.games) {
            if (g.main.ref.toString() in keep) addGame(g.main.ref, g.main.name, g.extras.map { it.ref }, cores, batch)
        }
    }

    // ---- GPU drivers ----

    /** A .zip laid out as an AdrenoTools driver (only the file list is read). */
    private fun isDriverZip(uri: Uri, name: String): Boolean {
        if (CoreMatch.extensionOf(name) != "zip") return false
        return runCatching {
            app.contentResolver.openFileDescriptor(uri, "r")?.use { pfd ->
                FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                    Archives.open(name, ch).use { r -> GpuDriverVault.looksLikeDriver(r.items.map { it.path }) }
                }
            }
        }.getOrNull() == true
    }

    private fun addDriver(name: String, batch: Batch, open: () -> InputStream?) {
        val entry = runCatching { open()?.use { drivers.add(it, name) } }
            .onFailure { Log.w(TAG, "GPU driver $name", it) }
            .getOrNull()
        batch.notes += when {
            entry == null -> strings.getString(R.string.gpu_not_driver, name)
            entry.missing.isNotEmpty() -> strings.getString(R.string.gpu_cannot_load, entry.name, entry.missing.joinToString())
            else -> strings.getString(R.string.gpu_added, entry.name)
        }
    }

    // ---- .zip, .7z and .rar ----

    /**
     * Archives that go in whole, without extracting, if some core opens
     * their extension:
     * - DOS .zip (with .exe/.com/.bat inside): DOSBox mounts the archive
     *   as a disk;
     * - arcade romset (several chips, no disc sheet or BIOS), if there is
     *   an arcade core: MAME reads the chips from inside the .zip.
     */
    private fun keepsWhole(uri: Uri, name: String, cores: List<CoreInfo>): Boolean {
        val ext = CoreMatch.extensionOf(name)
        if (cores.none { ext in it.extensions }) return false
        val arcade = cores.any { it.console == "arcade" && ext in it.extensions }
        return runCatching {
            app.contentResolver.openFileDescriptor(uri, "r")?.use { pfd ->
                FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                    Archives.open(name, ch).use { r -> keepsWhole(r.items, arcade) }
                }
            }
        }.getOrNull() == true
    }

    private suspend fun addArchive(uri: Uri, name: String, cores: List<CoreInfo>, batch: Batch) {
        val pfd = app.contentResolver.openFileDescriptor(uri, "r") ?: throw java.io.FileNotFoundException(name)
        try {
            pfd.use {
                FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                    Archives.open(name, ch).use { reader -> extract(reader, name, cores, batch) }
                }
            }
        } catch (e: Archives.Unreadable) {
            Log.w(TAG, "Archive $name", e)
            batch.notes += strings.getString(unreadableText(e.reason), name)
        }
    }

    private fun unreadableText(reason: Archives.Reason) = when (reason) {
        Archives.Reason.ENCRYPTED -> R.string.import_archive_encrypted
        Archives.Reason.MULTI_VOLUME -> R.string.import_archive_multi_volume
        Archives.Reason.UNSUPPORTED -> R.string.import_archive_unsupported
        Archives.Reason.DAMAGED -> R.string.import_archive_damaged
        Archives.Reason.MEMORY -> R.string.import_archive_memory
    }

    private suspend fun extract(reader: Archives.Reader, archiveName: String, cores: List<CoreInfo>, batch: Batch) {
        val items = reader.items
        val games = items.filter { opens(it.name, cores) || CoreMatch.extensionOf(it.name) in GameFiles.SHEETS }.toSet()
        val bios = items.filter { Bios.isCandidate(it.name, it.size) }.toSet()
        if (games.isEmpty() && bios.isEmpty()) {
            batch.notes += strings.getString(R.string.import_nothing_in_archive, archiveName)
            return
        }
        val gameBytes = games.sumOf { it.size.coerceAtLeast(0) }
        val gamesDir = File(app.filesDir, "games")
        val dest = File(gamesDir, AppFilesProvider.safeName(archiveName.substringBeforeLast('.'))?.takeIf { it != "games" && !it.startsWith(".") } ?: "jogo")
        if (games.isNotEmpty()) {
            gamesDir.mkdirs()
            val free = gamesDir.usableSpace
            if (gameBytes > free) {
                batch.notes += strings.getString(R.string.import_no_space, archiveName, sizeText(gameBytes), sizeText(free))
                return
            }
        }

        val total = (games + bios).sumOf { it.size.coerceAtLeast(0) }
        var done = 0L
        _progress.value = Progress(archiveName, 0, total)
        // Into a hidden folder first: a failure must not touch a game of the same name.
        val staging = if (games.isNotEmpty()) Staging.start(gamesDir) else null
        val written = ArrayList<File>()
        try {
            reader.read { item, content ->
                val isGame = item in games
                if (item in bios) {
                    val bytes = java.io.ByteArrayOutputStream().also { content.writeTo(it) }.toByteArray()
                    done += item.size.coerceAtLeast(0)
                    _progress.value = Progress(archiveName, done, total)
                    if (installIfBios(item.name, bytes.size.toLong(), batch) { bytes.inputStream() }) return@read
                    if (!isGame) return@read
                    val out = staging!!.file(item.name)
                    out.writeBytes(bytes)
                    written += out
                    return@read
                }
                if (!isGame) return@read
                val out = staging!!.file(item.name)
                written += out
                out.outputStream().use { o ->
                    content.writeTo(Counting(o) { n ->
                        done += n
                        _progress.value = Progress(archiveName, done, total)
                    })
                }
            }
        } catch (e: Exception) {
            // A game with only some of its files is useless.
            staging?.discard()
            throw e
        } finally {
            _progress.value = null
        }

        if (written.isEmpty()) {
            staging?.discard()
            return
        }
        val placed = staging!!.commit(written, dest)
        val byFile = placed.associateWith { providerUri(it) }
        val groups = GameFiles.group(placed, { it.name }, { f -> runCatching { f.readText() }.getOrNull() })
        for (g in groups) {
            if (g.missing.isNotEmpty()) batch.notes += strings.getString(R.string.toast_missing_files, g.main.name, g.missing.joinToString(", "))
            // A loose sheet that lists nothing from the archive isn't a game.
            if (CoreMatch.extensionOf(g.main.name) in GameFiles.SHEETS && g.extras.isEmpty() && !opens(g.main.name, cores)) continue
            addGame(byFile.getValue(g.main), g.main.name, g.extras.map { byFile.getValue(it) }, cores, batch)
        }
    }

    // ---- BIOS ----

    /**
     * If the file is a BIOS, installs it into the console's cores and returns true.
     * [open] is only called if the name and size leave it in doubt.
     */
    private fun installIfBios(name: String, size: Long, batch: Batch, open: () -> InputStream?): Boolean {
        val (match, bytes) = readBios(name, size, open) ?: return false
        // Kept stored: a core for the console installed later gets it automatically.
        val vault = BiosVault.get(app)
        runCatching { vault.keep(match, bytes) }.onFailure { Log.w(TAG, "Não guardou a BIOS ${match.path}", it) }
        val targets = CoreRegistry.query(app).filter { it.console in match.consoles }
        if (targets.isEmpty()) {
            batch.notes += strings.getString(R.string.import_bios_no_core, match.console)
            return true
        }
        val done = vault.install(match.path, bytes, targets)
        batch.notes += if (done.isEmpty()) {
            strings.getString(R.string.import_bios_failed, match.console)
        } else {
            strings.getString(R.string.import_bios_installed, match.console, done.distinct().joinToString(", "))
        }
        return true
    }

    /** The BIOS the file is, with its content; null if it isn't one. */
    private fun readBios(name: String, size: Long, open: () -> InputStream?): Pair<Bios.Match, ByteArray>? {
        // Arcade BIOS romsets (naomi.zip...) exceed the 8 MB of the PS2 ones.
        val limit = if (Archives.isArchive(name)) ARCHIVE_BIOS_MAX else Bios.PS2_SIZES.last + 1
        val bytes = runCatching { open()?.use { readUpTo(it, limit) } }.getOrNull() ?: return null
        val realSize = if (size >= 0) size else bytes.size.toLong()
        if (bytes.size.toLong() != realSize) return null
        val match = Bios.identify(name, realSize, bytes) ?: return null
        return match to bytes
    }

    // ---- Games ----

    private suspend fun addGame(uri: Uri, name: String, extras: List<Uri>, cores: List<CoreInfo>, batch: Batch) {
        val ext = CoreMatch.extensionOf(name)
        val candidates = CoreMatch.candidates(name, cores, library.sniffConsole(uri, name, extras))
        when {
            candidates.isEmpty() -> if (batch.ask) {
                batch.notes += if (ext.isEmpty()) strings.getString(R.string.toast_no_core_for_file) else strings.getString(R.string.toast_no_core_for_ext, ext)
            }
            candidates.size == 1 || !batch.ask -> {
                if (library.games.value.any { it.id == uri.toString() }) batch.existing += uri.toString()
                val game = withContext(Dispatchers.Main) { library.add(uri, name, candidates.first().console, candidates.first().id, extras) }
                batch.added += game
                // Added on purpose: a game the user had removed comes back for good.
                if (!batch.quiet) watched.forgetRemoved(game.id)
            }
            else -> batch.choose += Event.Choose(uri, name, extras, candidates)
        }
    }

    // ---- End ----

    private fun finish(batch: Batch, folder: Boolean) {
        batch.notes.forEach { emit(Event.Message(it)) }
        val new = batch.added.filter { it.id !in batch.existing }
        batch.added.lastOrNull()?.let { emit(Event.Added(it)) }
        when {
            batch.added.isEmpty() -> if (folder && batch.notes.isEmpty() && batch.choose.isEmpty()) {
                emit(Event.Message(strings.getString(R.string.toast_folder_empty)))
            }
            new.isEmpty() -> emit(
                Event.Message(if (folder) strings.getString(R.string.toast_folder_nothing_new) else strings.getString(R.string.toast_added, batch.added.last().title)),
            )
            new.size == 1 -> emit(Event.Message(strings.getString(R.string.toast_added, new.single().title)))
            else -> emit(Event.Message(strings.getString(R.string.toast_folder_added, new.size)))
        }
        batch.choose.forEach { emit(it) }
    }

    /** A step that failed becomes a notice, without stopping the others. */
    private suspend fun runStep(block: suspend () -> Unit) {
        try {
            block()
        } catch (e: Exception) {
            Log.w(TAG, "Adicionar falhou", e)
            emit(Event.Message(Failure.of(e).text(strings, R.string.import_failed)))
        }
    }

    private fun emit(e: Event) {
        _events.tryEmit(e)
    }

    // ---- Utilities ----

    private fun opens(name: String, cores: List<CoreInfo>): Boolean {
        val ext = CoreMatch.extensionOf(name)
        return ext.isNotEmpty() && ext !in Archives.EXTENSIONS && cores.any { ext in it.extensions }
    }

    private fun hasReadPermission(tree: Uri): Boolean =
        app.contentResolver.persistedUriPermissions.any { it.uri == tree && it.isReadPermission }

    /** "primary:Games/GBA" → "Games/GBA", for a folder whose name can't be read. */
    private fun fallbackName(tree: Uri): String =
        tree.lastPathSegment?.substringAfterLast(':')?.takeIf { it.isNotEmpty() } ?: tree.toString()

    private fun sizeOf(uri: Uri): Long = runCatching {
        app.contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { c ->
            if (c.moveToFirst() && !c.isNull(0)) c.getLong(0) else -1L
        }
    }.getOrNull() ?: -1L

    /** URI of a file in the app's folder through its provider (the same one the Files app uses). */
    private fun providerUri(f: File): Uri = DocumentsContract.buildDocumentUri(
        "${app.packageName}.documents",
        AppFilesProvider.docId(app.filesDir.canonicalFile, f.canonicalFile),
    )

    private fun sizeText(bytes: Long): String {
        val gb = bytes / 1e9
        return if (gb >= 1) String.format(java.util.Locale.getDefault(), "%.1f GB", gb) else "${bytes / 1_000_000} MB"
    }

    companion object {
        private const val TAG = "Importer"
        private val DOS_PROGRAMS = setOf("exe", "com", "bat")
        private const val ARCHIVE_BIOS_MAX = 64L * 1024 * 1024

        /** What stays in an archive that goes in whole (see [keepsWhole]); [arcade]: there's an arcade core that opens the extension. */
        internal fun keepsWhole(items: List<Archives.Item>, arcade: Boolean): Boolean {
            if (items.any { CoreMatch.extensionOf(it.name) in DOS_PROGRAMS }) return true
            return arcade && items.size >= 2 &&
                items.none { CoreMatch.extensionOf(it.name) in GameFiles.SHEETS || Bios.hasBiosName(it.name) }
        }

        /** Passes writes on to [out] and tells [progress] how many bytes, about once a megabyte. */
        private class Counting(out: java.io.OutputStream, private val progress: (Long) -> Unit) : java.io.FilterOutputStream(out) {
            private var pending = 0L

            override fun write(b: Int) {
                out.write(b)
                count(1)
            }

            override fun write(b: ByteArray, off: Int, len: Int) {
                out.write(b, off, len)
                count(len.toLong())
            }

            override fun flush() {
                out.flush()
                if (pending > 0) progress(pending).also { pending = 0 }
            }

            private fun count(n: Long) {
                pending += n
                if (pending >= 1 shl 20) progress(pending).also { pending = 0 }
            }
        }

        /** Reads up to [limit] bytes (the whole BIOS, never a game). */
        fun readUpTo(input: InputStream, limit: Long): ByteArray {
            val out = java.io.ByteArrayOutputStream()
            val buf = ByteArray(64 * 1024)
            while (out.size() < limit) {
                val n = input.read(buf, 0, minOf(buf.size.toLong(), limit - out.size()).toInt())
                if (n < 0) break
                out.write(buf, 0, n)
            }
            return out.toByteArray()
        }

        @Volatile
        private var instance: Importer? = null

        fun get(context: Context): Importer =
            instance ?: synchronized(this) { instance ?: Importer(context).also { instance = it } }
    }
}
