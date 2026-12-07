package com.anyconsole.shell.library

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.util.Log
import com.anyconsole.core.AppFilesProvider
import com.anyconsole.core.CoreFilesBridge
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.CoreRegistry
import com.anyconsole.shell.R
import com.anyconsole.shell.store.CoreStore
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
 * O "Adicionar" da biblioteca: arquivos soltos ou uma pasta inteira, e em
 * qualquer um dos dois:
 * - jogos entram na biblioteca (os arquivos continuam onde estão);
 * - BIOS ([Bios]) vão pra pasta `system` dos cores do console;
 * - .zip e .7z ([Archives]) têm os jogos extraídos pra pasta `games` do app
 *   (o core lê o jogo descompactado) e as BIOS instaladas. Um .zip de DOS
 *   entra inteiro, que o DOSBox abre compactado.
 *
 * Roda fora da interface e sobrevive à tela girar: um .7z de PS2 leva
 * minutos pra extrair. A interface ouve [events] e mostra [progress].
 */
class Importer private constructor(context: Context) {

    private val app = context.applicationContext
    private val library = GameLibrary.get(app)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val queue = Mutex()

    sealed interface Event {
        data class Message(val text: String) : Event

        /** Jogo novo na biblioteca: a interface pode selecioná-lo. */
        data class Added(val game: Game) : Event

        /** Mais de um core abre o jogo: o usuário escolhe. */
        data class Choose(val uri: Uri, val fileName: String, val extras: List<Uri>, val candidates: List<CoreInfo>) : Event
    }

    private val _events = MutableSharedFlow<Event>(extraBufferCapacity = 64)
    val events: SharedFlow<Event> = _events.asSharedFlow()

    /** Extração em andamento: nome do arquivo e bytes feitos/total. */
    data class Progress(val name: String, val done: Long, val total: Long)

    private val _progress = MutableStateFlow<Progress?>(null)
    val progress: StateFlow<Progress?> = _progress.asStateFlow()

    /** O que um "Adicionar" juntou, pra avisar no fim de uma vez. */
    private class Batch(
        /** Arquivos escolhidos um a um: pergunta o core quando há mais de um. */
        val ask: Boolean,
    ) {
        val added = ArrayList<Game>()
        val existing = HashSet<String>()
        val notes = ArrayList<String>()
        val choose = ArrayList<Event.Choose>()
    }

    // ---- Entradas ----

    fun importFiles(uris: List<Uri>) {
        if (uris.isEmpty()) return
        scope.launch {
            queue.withLock {
                val batch = Batch(ask = true)
                runStep { addFiles(uris, CoreRegistry.query(app), batch) }
                finish(batch, folder = false)
            }
        }
    }

    fun importFolder(tree: Uri) {
        // A permissão da pasta vale pros arquivos dentro dela, também depois de reiniciar.
        runCatching { app.contentResolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
        scope.launch {
            queue.withLock {
                emit(Event.Message(app.getString(R.string.toast_folder_scanning)))
                val batch = Batch(ask = false)
                runStep { addFolder(tree, CoreRegistry.query(app), batch) }
                finish(batch, folder = true)
            }
        }
    }

    // ---- Arquivos soltos ----

    private suspend fun addFiles(uris: List<Uri>, cores: List<CoreInfo>, batch: Batch) {
        val plain = ArrayList<Uri>()
        val names = HashMap<Uri, String>()
        for (uri in uris) {
            val name = library.displayName(uri)
            names[uri] = name
            val size = sizeOf(uri)
            when {
                Archives.isArchive(name) && !Bios.isNamed(name) && !keepsWhole(uri, name, cores) -> runStep { addArchive(uri, name, cores, batch) }
                Bios.isCandidate(name, size) && installIfBios(name, size, batch) { app.contentResolver.openInputStream(uri) } -> Unit
                else -> plain += uri
            }
        }
        if (plain.isEmpty()) return
        val groups = GameFiles.group(plain, { names.getValue(it) }, { library.readSheet(it) })
        for (g in groups) {
            val name = names.getValue(g.main)
            if (g.missing.isNotEmpty()) batch.notes += app.getString(R.string.toast_missing_files, name, g.missing.joinToString(", "))
            addGame(g.main, name, g.extras, cores, batch)
        }
    }

    // ---- Pasta ----

    private suspend fun addFolder(tree: Uri, cores: List<CoreInfo>, batch: Batch) {
        val resolver = app.contentResolver
        val folders = FolderScan.folders(DocumentTree.root(tree)) { DocumentTree.list(resolver, tree, it) }
        for (files in folders) {
            val rest = ArrayList<FolderScan.Entry<Uri>>()
            for (f in files) {
                when {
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

    // ---- .zip e .7z ----

    /**
     * Compactados que entram inteiros, sem extrair, se algum core abre a
     * extensão deles:
     * - .zip de DOS (com .exe/.com/.bat dentro): o DOSBox monta o compactado
     *   como disco;
     * - romset de arcade (vários chips, sem folha de disco nem BIOS), se há
     *   core de arcade: o MAME lê os chips de dentro do .zip.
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
        pfd.use {
            FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                Archives.open(name, ch).use { reader -> extract(reader, name, cores, batch) }
            }
        }
    }

    private suspend fun extract(reader: Archives.Reader, archiveName: String, cores: List<CoreInfo>, batch: Batch) {
        val items = reader.items
        val games = items.filter { opens(it.name, cores) || CoreMatch.extensionOf(it.name) in GameFiles.SHEETS }.toSet()
        val bios = items.filter { Bios.isCandidate(it.name, it.size) }.toSet()
        if (games.isEmpty() && bios.isEmpty()) {
            batch.notes += app.getString(R.string.import_nothing_in_archive, archiveName)
            return
        }
        val gameBytes = games.sumOf { it.size.coerceAtLeast(0) }
        val gamesDir = File(app.filesDir, "games")
        val dest = File(gamesDir, AppFilesProvider.safeName(archiveName.substringBeforeLast('.'))?.takeIf { it != "games" } ?: "jogo")
        if (games.isNotEmpty()) {
            gamesDir.mkdirs()
            val free = gamesDir.usableSpace
            if (gameBytes > free) {
                batch.notes += app.getString(R.string.import_no_space, archiveName, sizeText(gameBytes), sizeText(free))
                return
            }
            dest.mkdirs()
        }

        val total = (games + bios).sumOf { it.size.coerceAtLeast(0) }
        var done = 0L
        _progress.value = Progress(archiveName, 0, total)
        val written = ArrayList<File>()
        try {
            reader.read { item, input ->
                val isGame = item in games
                if (item in bios) {
                    val bytes = input.readBytes()
                    done += item.size.coerceAtLeast(0)
                    _progress.value = Progress(archiveName, done, total)
                    if (installIfBios(item.name, bytes.size.toLong(), batch) { bytes.inputStream() }) return@read
                    if (!isGame) return@read
                    val out = File(dest, item.name)
                    out.writeBytes(bytes)
                    written += out
                    return@read
                }
                if (!isGame) return@read
                val out = File(dest, item.name)
                written += out
                out.outputStream().use { o ->
                    val buf = ByteArray(1 shl 20)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        o.write(buf, 0, n)
                        done += n
                        _progress.value = Progress(archiveName, done, total)
                    }
                }
            }
        } catch (e: Exception) {
            // O que ficou pela metade não serve pra nada.
            written.lastOrNull()?.delete()
            throw e
        } finally {
            _progress.value = null
        }

        if (written.isEmpty()) {
            if (dest.exists() && dest.list().isNullOrEmpty()) dest.delete()
            return
        }
        val byFile = written.associateWith { providerUri(it) }
        val groups = GameFiles.group(written, { it.name }, { f -> runCatching { f.readText() }.getOrNull() })
        for (g in groups) {
            if (g.missing.isNotEmpty()) batch.notes += app.getString(R.string.toast_missing_files, g.main.name, g.missing.joinToString(", "))
            // Folha solta que não cita nada do compactado não é jogo.
            if (CoreMatch.extensionOf(g.main.name) in GameFiles.SHEETS && g.extras.isEmpty() && !opens(g.main.name, cores)) continue
            addGame(byFile.getValue(g.main), g.main.name, g.extras.map { byFile.getValue(it) }, cores, batch)
        }
    }

    // ---- BIOS ----

    /**
     * Se o arquivo for uma BIOS, instala nos cores do console e devolve true.
     * [open] só é chamado se o nome e o tamanho deixam a dúvida.
     */
    private fun installIfBios(name: String, size: Long, batch: Batch, open: () -> InputStream?): Boolean {
        // Romsets de BIOS de arcade (naomi.zip...) passam dos 8 MB das de PS2.
        val limit = if (Archives.isArchive(name)) ARCHIVE_BIOS_MAX else Bios.PS2_SIZES.last + 1
        val bytes = runCatching { open()?.use { readUpTo(it, limit) } }.getOrNull() ?: return false
        val realSize = if (size >= 0) size else bytes.size.toLong()
        if (bytes.size.toLong() != realSize) return false
        val match = Bios.identify(name, realSize, bytes) ?: return false
        val targets = CoreRegistry.query(app).filter { it.console in match.consoles }
        if (targets.isEmpty()) {
            batch.notes += app.getString(R.string.import_bios_no_core, match.console)
            return true
        }
        val done = ArrayList<String>()
        var wroteShared = false
        for (core in targets) {
            val ok = runCatching {
                if (core.runtimeId != null) {
                    // Cores baixados dividem uma pasta system só.
                    if (!wroteShared) {
                        File(CoreStore.systemDir(app), match.path).apply { parentFile?.mkdirs() }.writeBytes(bytes)
                        wroteShared = true
                    }
                } else {
                    writeToPlugin(core.packageName, match.path, bytes)
                }
            }.onFailure { Log.w(TAG, "BIOS ${match.path} em ${core.label}", it) }.isSuccess
            if (ok) done += core.label.removePrefix("AnyConsole ")
        }
        batch.notes += if (done.isEmpty()) {
            app.getString(R.string.import_bios_failed, match.console)
        } else {
            app.getString(R.string.import_bios_installed, match.console, done.distinct().joinToString(", "))
        }
        return true
    }

    /** Grava em `system/<path>` de um plugin, pelo [CoreFilesBridge] dele. */
    private fun writeToPlugin(pkg: String, path: String, bytes: ByteArray) {
        val resolver = app.contentResolver
        val authority = CoreFilesBridge.authority(pkg)
        fun uri(id: String, children: Boolean = false) = Uri.Builder().scheme("content").authority(authority).path(id)
            .apply { if (children) appendQueryParameter("children", "1") }.build()

        var dir = "${AppFilesProvider.ROOT_ID}/system"
        for (part in path.split('/').dropLast(1)) {
            val exists = resolver.query(uri(dir, children = true), null, null, null, null)?.use { c ->
                var found = false
                while (c.moveToNext()) if (c.getString(1) == part && c.getInt(2) == 1) found = true
                found
            } ?: throw java.io.FileNotFoundException("o core $pkg não respondeu")
            dir = if (exists) {
                "$dir/$part"
            } else {
                val extras = Bundle().apply {
                    putString(CoreFilesBridge.EXTRA_NAME, part)
                    putBoolean(CoreFilesBridge.EXTRA_DIR, true)
                }
                resolver.call(Uri.parse("content://$authority"), CoreFilesBridge.CREATE, dir, extras)
                    ?.getString(CoreFilesBridge.EXTRA_ID) ?: throw java.io.FileNotFoundException("não deu pra criar $part")
            }
        }
        val file = "$dir/${path.substringAfterLast('/')}"
        resolver.openOutputStream(uri(file), "wt")?.use { it.write(bytes) }
            ?: throw java.io.FileNotFoundException("não deu pra gravar $file")
    }

    // ---- Jogos ----

    private suspend fun addGame(uri: Uri, name: String, extras: List<Uri>, cores: List<CoreInfo>, batch: Batch) {
        val ext = CoreMatch.extensionOf(name)
        val candidates = CoreMatch.candidates(name, cores, library.sniffConsole(uri, name, extras))
        when {
            candidates.isEmpty() -> if (batch.ask) {
                batch.notes += if (ext.isEmpty()) app.getString(R.string.toast_no_core_for_file) else app.getString(R.string.toast_no_core_for_ext, ext)
            }
            candidates.size == 1 || !batch.ask -> {
                if (library.games.value.any { it.id == uri.toString() }) batch.existing += uri.toString()
                val game = withContext(Dispatchers.Main) { library.add(uri, name, candidates.first().console, candidates.first().id, extras) }
                batch.added += game
            }
            else -> batch.choose += Event.Choose(uri, name, extras, candidates)
        }
    }

    // ---- Fim ----

    private fun finish(batch: Batch, folder: Boolean) {
        batch.notes.forEach { emit(Event.Message(it)) }
        val new = batch.added.filter { it.id !in batch.existing }
        batch.added.lastOrNull()?.let { emit(Event.Added(it)) }
        when {
            batch.added.isEmpty() -> if (folder && batch.notes.isEmpty() && batch.choose.isEmpty()) {
                emit(Event.Message(app.getString(R.string.toast_folder_empty)))
            }
            new.isEmpty() -> emit(
                Event.Message(if (folder) app.getString(R.string.toast_folder_nothing_new) else app.getString(R.string.toast_added, batch.added.last().title)),
            )
            new.size == 1 -> emit(Event.Message(app.getString(R.string.toast_added, new.single().title)))
            else -> emit(Event.Message(app.getString(R.string.toast_folder_added, new.size)))
        }
        batch.choose.forEach { emit(it) }
    }

    /** Uma etapa que falhou vira aviso, sem parar as outras. */
    private suspend fun runStep(block: suspend () -> Unit) {
        try {
            block()
        } catch (e: Exception) {
            Log.w(TAG, "Adicionar falhou", e)
            emit(Event.Message(app.getString(R.string.import_failed, e.message ?: e.javaClass.simpleName)))
        }
    }

    private fun emit(e: Event) {
        _events.tryEmit(e)
    }

    // ---- Utilidades ----

    private fun opens(name: String, cores: List<CoreInfo>): Boolean {
        val ext = CoreMatch.extensionOf(name)
        return ext.isNotEmpty() && ext !in Archives.EXTENSIONS && cores.any { ext in it.extensions }
    }

    private fun sizeOf(uri: Uri): Long = runCatching {
        app.contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { c ->
            if (c.moveToFirst() && !c.isNull(0)) c.getLong(0) else -1L
        }
    }.getOrNull() ?: -1L

    /** Endereço de um arquivo da pasta do app no provider dele (o mesmo que o app Arquivos usa). */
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

        /** O que fica num compactado que entra inteiro (ver [keepsWhole]); [arcade]: há core de arcade que abre a extensão. */
        internal fun keepsWhole(items: List<Archives.Item>, arcade: Boolean): Boolean {
            if (items.any { CoreMatch.extensionOf(it.name) in DOS_PROGRAMS }) return true
            return arcade && items.size >= 2 &&
                items.none { CoreMatch.extensionOf(it.name) in GameFiles.SHEETS || Bios.hasBiosName(it.name) }
        }

        /** Lê até [limit] bytes (a BIOS inteira, nunca um jogo). */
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
