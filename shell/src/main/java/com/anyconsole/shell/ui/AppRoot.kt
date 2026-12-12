package com.anyconsole.shell.ui

import android.content.Context
import android.net.Uri
import android.text.format.DateFormat
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.CoreRegistry
import com.anyconsole.shell.GameActivity
import com.anyconsole.shell.game.SaveStates
import com.anyconsole.shell.R
import com.anyconsole.shell.library.BiosVault
import com.anyconsole.shell.library.CoreMatch
import com.anyconsole.shell.library.Game
import com.anyconsole.shell.library.GameLibrary
import com.anyconsole.shell.library.Importer
import com.anyconsole.shell.library.WatchedFolders
import com.anyconsole.shell.settings.SettingsScreen
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.components.AcToast
import com.anyconsole.shell.ui.components.NavRail
import com.anyconsole.shell.ui.components.RailItem
import com.anyconsole.shell.ui.components.rememberToastState
import com.anyconsole.shell.ui.cores.CoresScreen
import com.anyconsole.shell.ui.empty.NoCoresState
import com.anyconsole.shell.store.CoreStore
import com.anyconsole.shell.ui.empty.NoGamesState
import com.anyconsole.shell.ui.library.AddChoiceDialog
import com.anyconsole.shell.ui.library.ChooseCoreDialog
import com.anyconsole.shell.ui.library.GameDetailsDialog
import com.anyconsole.shell.ui.library.ImportProgressBar
import com.anyconsole.shell.ui.library.LibraryScreen
import com.anyconsole.shell.ui.library.Selection
import com.anyconsole.shell.ui.library.Shortcuts
import com.anyconsole.shell.ui.theme.AcMotion
import com.anyconsole.shell.ui.theme.AcTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class Destination { Library, Cores, Settings }

/** Chosen game that more than one core opens: waits for the user to pick. */
private data class PendingAdd(val uri: Uri, val fileName: String, val extras: List<Uri>, val candidates: List<CoreInfo>)

/**
 * [launchGame]: id of a game to open as soon as the cores are loaded (home
 * screen shortcut); [onLaunched] signals that it has been opened.
 */
@Composable
fun AppRoot(launchGame: String? = null, onLaunched: () -> Unit = {}) {
    val context = LocalContext.current
    val library = remember { GameLibrary.get(context) }
    val games by library.games.collectAsState()
    val toast = rememberToastState()

    var cores by remember { mutableStateOf(emptyList<CoreInfo>()) }
    // Cores can be installed or removed while the app is in the background.
    // Automatic save backup (option): when returning to the app, at most once an hour.
    val backupScope = rememberCoroutineScope()
    LifecycleResumeEffect(Unit) {
        cores = CoreRegistry.query(context)
        val settings = com.anyconsole.shell.settings.AppSettings(context)
        val folder = settings.backupFolder
        if (folder != null && System.currentTimeMillis() - settings.lastBackup > BACKUP_EVERY_MS) {
            settings.lastBackup = System.currentTimeMillis()
            backupScope.launch(Dispatchers.IO) {
                if (!com.anyconsole.shell.library.SaveBackup.toFolder(context, Uri.parse(folder))) settings.lastBackup = 0L
            }
        }
        onPauseOrDispose { }
    }

    // Stored BIOS files go to the cores installed after them.
    val strBiosSynced = stringResource(R.string.bios_synced)
    LaunchedEffect(cores) {
        if (cores.isEmpty()) return@LaunchedEffect
        val done = withContext(Dispatchers.IO) { runCatching { BiosVault.get(context).sync(cores) }.getOrDefault(emptyList()) }
        if (done.isNotEmpty()) toast.show(strBiosSynced.format(done.joinToString(" · ")))
        // Games added before their format was read by content (a Wii .rvz on the GameCube).
        withContext(Dispatchers.IO) { runCatching { library.recheckConsoles(cores) } }
    }

    var destination by rememberSaveable { mutableStateOf(Destination.Library) }
    var selection by rememberSaveable { mutableStateOf<String?>(null) }
    var detailsFor by rememberSaveable { mutableStateOf<String?>(null) }
    // Queue: the picker accepts several files, and each ambiguous game asks once.
    var pendingAdds by remember { mutableStateOf(emptyList<PendingAdd>()) }
    // The current screen's main action: gets focus on the first controller key
    // press, instead of focus landing on the rail's first item.
    // The root keeps focus until the first key press: Compose only delivers keys
    // to whoever is on the focus path, so without this the interceptor doesn't run.
    val primaryFocus = remember { FocusRequester() }
    val rootFocus = remember { FocusRequester() }
    var rootHasOwnFocus by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { runCatching { rootFocus.requestFocus() } }

    val strAdded = stringResource(R.string.toast_added)
    val strRemoved = stringResource(R.string.toast_removed)
    val strCoreMissing = stringResource(R.string.toast_core_missing)
    val strNoCoreForExt = stringResource(R.string.toast_no_core_for_ext)
    val strNoCoreForFile = stringResource(R.string.toast_no_core_for_file)

    fun addGame(uri: Uri, fileName: String, extras: List<Uri>, core: CoreInfo) {
        val game = library.add(uri, fileName, core.console, core.id, extras)
        WatchedFolders.get(context).forgetRemoved(game.id)
        selection = Selection("console:${game.console}", game.id).encode()
        destination = Destination.Library
        toast.show(strAdded.format(game.title))
    }

    // "Add": games, BIOS, .zip, .7z and .rar, from loose files or from a folder.
    // The Importer, outside the UI, decides what each thing is.
    val importer = remember { Importer.get(context) }
    val importProgress by importer.progress.collectAsState()
    var choosingAdd by remember { mutableStateOf(false) }
    LaunchedEffect(importer) {
        importer.events.collect { e ->
            when (e) {
                is Importer.Event.Message -> toast.show(e.text)
                is Importer.Event.Added -> {
                    cores = CoreRegistry.query(context)
                    selection = Selection("console:${e.game.console}", e.game.id).encode()
                    destination = Destination.Library
                }
                is Importer.Event.Choose -> pendingAdds = pendingAdds + PendingAdd(e.uri, e.fileName, e.extras, e.candidates)
            }
        }
    }
    // Games copied into the watched folders since the last time; the Importer
    // keeps it to once per app start. After the collector above, so its notice is seen.
    LaunchedEffect(Unit) { importer.rescanOnStart() }
    val pickFiles = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        importer.importFiles(uris)
    }
    val pickFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree ->
        if (tree != null) importer.importFolder(tree)
    }

    /** Opens the game; [resume]: from the point saved on exit, if any. */
    fun launch(game: Game, resume: Boolean) {
        val core = CoreMatch.resolve(game, cores)
        if (core == null) {
            toast.show(
                when (CoreMatch.noCore(game.fileName, game.coreId, cores)) {
                    CoreMatch.NoCore.CORE_GONE -> strCoreMissing
                    CoreMatch.NoCore.EXTENSION -> strNoCoreForExt.format(game.extension)
                    CoreMatch.NoCore.FILE -> strNoCoreForFile
                },
            )
            return
        }
        library.markPlayed(game)
        context.startActivity(GameActivity.intent(context, core, game.uri, game.extras, game.console, resume))
    }

    fun launch(game: Game) = launch(game, resume = true)

    // Home screen shortcut: opens the game once the cores are loaded.
    val strShortcutGone = stringResource(R.string.shortcut_gone)
    LaunchedEffect(launchGame, cores) {
        val id = launchGame ?: return@LaunchedEffect
        if (cores.isEmpty()) return@LaunchedEffect
        val game = games.firstOrNull { it.id == id }
        if (game != null) launch(game) else toast.show(strShortcutGone)
        onLaunched()
    }

    var query by rememberSaveable { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    val strCoverNone = stringResource(R.string.cover_none)
    val strCoverBad = stringResource(R.string.cover_bad)
    val strShortcutNo = stringResource(R.string.shortcut_unsupported)
    // Notices from inside the details: the app's notice would sit under the Dialog
    // (another window), so the system one is used, which shows on top.
    fun dialogToast(text: String) = android.widget.Toast.makeText(context, text, android.widget.Toast.LENGTH_SHORT).show()
    // Cover picked by the user for the game in the details.
    var coverFor by rememberSaveable { mutableStateOf<String?>(null) }
    val pickCover = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val game = games.firstOrNull { it.id == coverFor }
        coverFor = null
        if (uri == null || game == null) return@rememberLauncherForActivityResult
        scope.launch {
            val ok = withContext(Dispatchers.IO) { library.setCover(game, uri) }
            if (!ok) dialogToast(strCoverBad)
        }
    }
    fun fetchCover(game: Game) {
        scope.launch {
            val found = withContext(Dispatchers.IO) { library.fetchCovers(listOf(game), force = true) }
            if (found == 0) dialogToast(strCoverNone)
        }
    }
    // Automatic covers (option): one attempt per game, without blocking the screen.
    val autoCovers = remember { com.anyconsole.shell.settings.AppSettings(context) }.autoCovers
    LaunchedEffect(games.size, autoCovers) {
        if (!autoCovers) return@LaunchedEffect
        withContext(Dispatchers.IO) { runCatching { library.fetchCovers(games) } }
    }

    BackHandler(enabled = destination != Destination.Library) { destination = Destination.Library }

    Box(
        Modifier
            .fillMaxSize()
            .background(AcTheme.colors.background)
            .focusRequester(rootFocus)
            .onFocusChanged { rootHasOwnFocus = it.isFocused }
            .onPreviewKeyEvent { e ->
                if (rootHasOwnFocus && e.type == KeyEventType.KeyDown && e.key in DPAD_KEYS) {
                    runCatching { primaryFocus.requestFocus() }.isSuccess
                } else {
                    false
                }
            }
            .focusable(),
    ) {
        Row(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout)) {
            NavRail(
                items = listOf(
                    RailItem(stringResource(R.string.nav_library), AcIcons.Library, destination == Destination.Library) {
                        destination = Destination.Library
                    },
                    RailItem(stringResource(R.string.nav_cores), AcIcons.Cores, destination == Destination.Cores) {
                        destination = Destination.Cores
                    },
                    RailItem(stringResource(R.string.nav_options), AcIcons.Sliders, destination == Destination.Settings) {
                        destination = Destination.Settings
                    },
                ),
                actions = listOf(
                    RailItem(stringResource(R.string.nav_add), AcIcons.Add, false) { choosingAdd = true },
                ),
            )
            AnimatedContent(
                targetState = destination,
                transitionSpec = { fadeIn(tween(AcMotion.SCREEN_FADE_MS)) togetherWith fadeOut(tween(AcMotion.SCREEN_FADE_MS)) },
                label = "destination",
                modifier = Modifier.weight(1f),
            ) { dest ->
                when (dest) {
                    Destination.Library -> when {
                        games.isNotEmpty() -> LibraryScreen(
                            games = games,
                            cores = cores,
                            selection = Selection.decode(selection),
                            onSelect = { selection = it.encode() },
                            onLaunch = ::launch,
                            onDetails = { detailsFor = it.id },
                            primaryFocus = primaryFocus,
                            query = query,
                            onQuery = { query = it },
                        )
                        cores.isEmpty() -> NoCoresState(
                            onRescan = { cores = CoreRegistry.query(context) },
                            primaryFocus = primaryFocus,
                            onDownload = if (CoreStore.enabled) ({ destination = Destination.Cores }) else null,
                        )
                        else -> NoGamesState(
                            extensions = extensionsSummary(context, cores),
                            onAdd = { choosingAdd = true },
                            primaryFocus = primaryFocus,
                        )
                    }
                    Destination.Cores -> CoresScreen(cores, onRescan = { cores = CoreRegistry.query(context) })
                    Destination.Settings -> SettingsScreen(games = games, onMessage = toast::show, primaryFocus = primaryFocus)
                }
            }
        }

        Clock(
            Modifier
                .align(Alignment.TopEnd)
                .windowInsetsPadding(WindowInsets.displayCutout)
                .padding(top = 16.dp, end = 24.dp),
        )
        importProgress?.let { p ->
            ImportProgressBar(p, Modifier.align(Alignment.BottomCenter).padding(bottom = 88.dp))
        }
        AcToast(toast, Modifier.align(Alignment.BottomCenter).padding(bottom = 24.dp))
    }

    if (choosingAdd) {
        AddChoiceDialog(
            onFiles = { choosingAdd = false; pickFiles.launch(arrayOf("*/*")) },
            onFolder = { choosingAdd = false; pickFolder.launch(null) },
            onDismiss = { choosingAdd = false },
        )
    }

    games.firstOrNull { it.id == detailsFor }?.let { game ->
        GameDetailsDialog(
            game = game,
            core = CoreMatch.resolve(game, cores),
            canContinue = remember(game.id) {
                CoreMatch.resolve(game, cores)?.let { core ->
                    SaveStates(
                        java.io.File(context.filesDir, "states"),
                        game.uri.toString(),
                        SaveStates.coreKey(core.runtimeId, core.packageName, core.serviceName),
                    ).hasAuto()
                } ?: false
            },
            onPlay = { detailsFor = null; launch(game) },
            onFromStart = { detailsFor = null; launch(game, resume = false) },
            onRemove = {
                detailsFor = null
                library.remove(game)
                WatchedFolders.get(context).noteRemoved(game.id)
                toast.show(strRemoved.format(game.title))
            },
            onDismiss = { detailsFor = null },
            onFavorite = { library.setFavorite(game, !game.favorite) },
            onRename = { library.rename(game, it) },
            onPickCover = {
                coverFor = game.id
                runCatching { pickCover.launch(arrayOf("image/*")) }
            },
            onFetchCover = { fetchCover(game) },
            onClearCover = { library.setCover(game, null as ByteArray?) },
            onShortcut = { if (!Shortcuts.pin(context, game)) dialogToast(strShortcutNo) },
        )
    }

    pendingAdds.firstOrNull()?.let { p ->
        ChooseCoreDialog(
            fileName = p.fileName,
            cores = p.candidates,
            onChoose = { core -> pendingAdds = pendingAdds.drop(1); addGame(p.uri, p.fileName, p.extras, core) },
            onDismiss = { pendingAdds = pendingAdds.drop(1) },
        )
    }
}

private const val BACKUP_EVERY_MS = 60 * 60 * 1000L

private val DPAD_KEYS = setOf(Key.DirectionUp, Key.DirectionDown, Key.DirectionLeft, Key.DirectionRight, Key.DirectionCenter)

private fun extensionsSummary(context: Context, cores: List<CoreInfo>): String {
    // Actually declared extensions; "any file" only when there are none
    // (generic cores, like the test one).
    val specific = cores.flatMap { it.extensions }.filter { it != "*" }.distinct()
    if (specific.isEmpty()) return context.getString(R.string.empty_any_file)
    return specific.sorted().joinToString(", ") { ".$it" }
}

@Composable
private fun Clock(modifier: Modifier = Modifier) {
    val context = LocalContext.current
    var now by remember { mutableStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            now = System.currentTimeMillis()
            delay(60_000 - now % 60_000)
        }
    }
    Text(
        DateFormat.getTimeFormat(context).format(now),
        style = AcTheme.type.label,
        color = AcTheme.colors.textSecondary,
        modifier = modifier,
    )
}
