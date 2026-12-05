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
import com.anyconsole.shell.R
import com.anyconsole.shell.library.CoreMatch
import com.anyconsole.shell.library.Game
import com.anyconsole.shell.library.GameLibrary
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.components.AcToast
import com.anyconsole.shell.ui.components.NavRail
import com.anyconsole.shell.ui.components.RailItem
import com.anyconsole.shell.ui.components.rememberToastState
import com.anyconsole.shell.ui.cores.CoresScreen
import com.anyconsole.shell.ui.empty.NoCoresState
import com.anyconsole.shell.ui.empty.NoGamesState
import com.anyconsole.shell.ui.library.ChooseCoreDialog
import com.anyconsole.shell.ui.library.GameDetailsDialog
import com.anyconsole.shell.ui.library.LibraryScreen
import com.anyconsole.shell.ui.library.Selection
import com.anyconsole.shell.ui.theme.AcMotion
import com.anyconsole.shell.ui.theme.AcTheme
import kotlinx.coroutines.delay

private enum class Destination { Library, Cores }

/** Arquivo escolhido que mais de um core abre: espera o usuário escolher. */
private data class PendingAdd(val uri: Uri, val fileName: String, val candidates: List<CoreInfo>)

@Composable
fun AppRoot() {
    val context = LocalContext.current
    val library = remember { GameLibrary.get(context) }
    val games by library.games.collectAsState()
    val toast = rememberToastState()

    var cores by remember { mutableStateOf(emptyList<CoreInfo>()) }
    // Cores podem ser instalados ou removidos com o app em segundo plano.
    LifecycleResumeEffect(Unit) {
        cores = CoreRegistry.query(context)
        onPauseOrDispose { }
    }

    var destination by rememberSaveable { mutableStateOf(Destination.Library) }
    var selection by rememberSaveable { mutableStateOf<String?>(null) }
    var detailsFor by rememberSaveable { mutableStateOf<String?>(null) }
    var pendingAdd by remember { mutableStateOf<PendingAdd?>(null) }
    // Ação principal da tela atual: recebe o foco na primeira tecla do controle,
    // em vez de o foco cair no primeiro item do trilho.
    // A raiz fica com o foco até a primeira tecla: o Compose só entrega tecla
    // a quem está no caminho do foco, então sem isto o interceptador não roda.
    val primaryFocus = remember { FocusRequester() }
    val rootFocus = remember { FocusRequester() }
    var rootHasOwnFocus by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { runCatching { rootFocus.requestFocus() } }

    val strAdded = stringResource(R.string.toast_added)
    val strRemoved = stringResource(R.string.toast_removed)
    val strNoCoreExt = stringResource(R.string.toast_no_core_for_ext)
    val strNoCoreFile = stringResource(R.string.toast_no_core_for_file)
    val strCoreMissing = stringResource(R.string.toast_core_missing)

    fun addGame(uri: Uri, fileName: String, core: CoreInfo) {
        val game = library.add(uri, fileName, core.console, core.id)
        selection = Selection("console:${game.console}", game.id).encode()
        destination = Destination.Library
        toast.show(strAdded.format(game.title))
    }

    val pickGame = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        // Consulta de novo: se o sistema matou o app com o seletor aberto, a
        // lista em memória volta vazia antes do onResume.
        cores = CoreRegistry.query(context)
        val name = library.displayName(uri)
        val ext = CoreMatch.extensionOf(name)
        val candidates = CoreMatch.candidates(name, cores)
        when {
            candidates.isEmpty() -> toast.show(if (ext.isEmpty()) strNoCoreFile else strNoCoreExt.format(ext))
            candidates.size == 1 -> addGame(uri, name, candidates.single())
            else -> pendingAdd = PendingAdd(uri, name, candidates)
        }
    }

    fun launch(game: Game) {
        val core = CoreMatch.resolve(game, cores)
        if (core == null) {
            toast.show(strCoreMissing)
            return
        }
        library.markPlayed(game)
        context.startActivity(GameActivity.intent(context, core, game.uri))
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
                ),
                action = RailItem(stringResource(R.string.nav_add), AcIcons.Add, false) {
                    pickGame.launch(arrayOf("*/*"))
                },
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
                        )
                        cores.isEmpty() -> NoCoresState(onRescan = { cores = CoreRegistry.query(context) }, primaryFocus = primaryFocus)
                        else -> NoGamesState(
                            extensions = extensionsSummary(context, cores),
                            onAdd = { pickGame.launch(arrayOf("*/*")) },
                            primaryFocus = primaryFocus,
                        )
                    }
                    Destination.Cores -> CoresScreen(cores, onRescan = { cores = CoreRegistry.query(context) })
                }
            }
        }

        Clock(
            Modifier
                .align(Alignment.TopEnd)
                .windowInsetsPadding(WindowInsets.displayCutout)
                .padding(top = 16.dp, end = 24.dp),
        )
        AcToast(toast, Modifier.align(Alignment.BottomCenter).padding(bottom = 24.dp))
    }

    games.firstOrNull { it.id == detailsFor }?.let { game ->
        GameDetailsDialog(
            game = game,
            core = CoreMatch.resolve(game, cores),
            onPlay = { detailsFor = null; launch(game) },
            onRemove = {
                detailsFor = null
                library.remove(game)
                toast.show(strRemoved.format(game.title))
            },
            onDismiss = { detailsFor = null },
        )
    }

    pendingAdd?.let { p ->
        ChooseCoreDialog(
            fileName = p.fileName,
            cores = p.candidates,
            onChoose = { core -> pendingAdd = null; addGame(p.uri, p.fileName, core) },
            onDismiss = { pendingAdd = null },
        )
    }
}

private val DPAD_KEYS = setOf(Key.DirectionUp, Key.DirectionDown, Key.DirectionLeft, Key.DirectionRight, Key.DirectionCenter)

private fun extensionsSummary(context: Context, cores: List<CoreInfo>): String {
    // Extensões declaradas de verdade; "qualquer arquivo" só quando não há
    // nenhuma (cores genéricos, como o de teste).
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
