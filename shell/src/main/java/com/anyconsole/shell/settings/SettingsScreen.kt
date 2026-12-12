package com.anyconsole.shell.settings

import androidx.activity.compose.BackHandler
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.R
import com.anyconsole.shell.cheevos.Cheevos
import com.anyconsole.shell.cheevos.CheevosLogin
import com.anyconsole.shell.game.AimRows
import com.anyconsole.shell.game.runaheadLabel
import com.anyconsole.shell.game.CoreOptionStore
import com.anyconsole.shell.game.PadMapping
import com.anyconsole.shell.game.padLabel
import com.anyconsole.shell.library.Consoles
import com.anyconsole.shell.library.Game
import com.anyconsole.shell.library.GameLibrary
import com.anyconsole.shell.library.GpuDriverVault
import com.anyconsole.shell.library.Importer
import com.anyconsole.shell.library.WatchedFolders
import com.anyconsole.shell.library.SaveBackup
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import com.anyconsole.shell.touch.TouchSettings
import androidx.compose.ui.text.input.KeyboardCapitalization
import com.anyconsole.shell.netplay.stream.StreamViewerActivity
import com.anyconsole.shell.report.ProblemReport
import com.anyconsole.shell.ui.appearance.AcTextField
import com.anyconsole.shell.ui.appearance.ThemeScreen
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.theme.AcTheme
import com.anyconsole.shell.ui.theme.ThemeStore
import kotlin.math.roundToInt

private enum class SettingsTab { GENERAL, CONTROLS, GAMES }

/**
 * App settings, in the start menu, in tabs: General (theme, video, audio),
 * Controls (on-screen and physical) and Games (what each game changes on top).
 * What depends on the core (its options, button positions) is in the game menu.
 */
@Composable
fun SettingsScreen(games: List<Game>, onMessage: (String) -> Unit, primaryFocus: FocusRequester?) {
    val context = LocalContext.current
    var showTheme by rememberSaveable { mutableStateOf(false) }
    var tab by rememberSaveable { mutableStateOf(SettingsTab.GENERAL) }
    var gameId by rememberSaveable { mutableStateOf<String?>(null) }

    if (showTheme) {
        BackHandler { showTheme = false }
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.padding(start = 24.dp, top = 20.dp)) {
                AcButton(stringResource(R.string.menu_back), onClick = { showTheme = false }, focusRequester = primaryFocus)
            }
            Box(Modifier.weight(1f)) {
                ThemeScreen(store = remember { ThemeStore.get(context) }, onMessage = onMessage)
            }
        }
        return
    }
    games.firstOrNull { it.id == gameId }?.let { game ->
        BackHandler { gameId = null }
        GamePage(game, onBack = { gameId = null }, onMessage = onMessage, primaryFocus = primaryFocus)
        return
    }

    val settings = remember { AppSettings(context) }
    val touch = remember { TouchSettings(context) }
    val pad = remember { PadMapping(context) }
    var view by remember { mutableStateOf(settings.view) }
    var autoHide by remember { mutableStateOf(settings.autoHideTouch) }
    var autoCovers by remember { mutableStateOf(settings.autoCovers) }
    val coverScope = rememberCoroutineScope()
    var backupFolder by remember { mutableStateOf(settings.backupFolder) }
    var lastBackup by remember { mutableStateOf(settings.lastBackup) }
    val strBackupDone = stringResource(R.string.backup_done)
    val strBackupFailed = stringResource(R.string.backup_failed)
    val strRestored = stringResource(R.string.backup_restored)
    val strAutoOn = stringResource(R.string.backup_auto_started)
    val backupTo = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        coverScope.launch {
            val n = withContext(Dispatchers.IO) {
                runCatching { context.contentResolver.openOutputStream(uri, "wt")?.use { SaveBackup.write(context, it) } }.getOrNull()
            }
            onMessage(if (n != null) strBackupDone.format(n) else strBackupFailed)
        }
    }
    val restoreFrom = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        coverScope.launch {
            val n = withContext(Dispatchers.IO) {
                runCatching { context.contentResolver.openInputStream(uri)?.use { SaveBackup.restore(context, it) } }.getOrNull()
            }
            onMessage(if (n != null) strRestored.format(n) else strBackupFailed)
        }
    }
    val pickBackupFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree ->
        if (tree == null) return@rememberLauncherForActivityResult
        runCatching {
            context.contentResolver.takePersistableUriPermission(
                tree,
                android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
            )
        }
        settings.backupFolder = tree.toString()
        backupFolder = settings.backupFolder
        coverScope.launch {
            val ok = withContext(Dispatchers.IO) { SaveBackup.toFolder(context, tree) }
            if (ok) {
                settings.lastBackup = System.currentTimeMillis()
                lastBackup = settings.lastBackup
            }
            onMessage(if (ok) strAutoOn else strBackupFailed)
        }
    }
    val watched = remember { WatchedFolders.get(context) }
    val watchedFolders by watched.folders.collectAsState()
    val drivers = remember { GpuDriverVault.get(context) }
    val driverList by drivers.entries.collectAsState()
    val activeDriver by drivers.active.collectAsState()
    val strDriverAdded = stringResource(R.string.gpu_added)
    val strNotDriver = stringResource(R.string.gpu_not_driver)
    val strCannotLoad = stringResource(R.string.gpu_cannot_load)
    val pickDriver = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        coverScope.launch {
            val name = withContext(Dispatchers.IO) { runCatching { GameLibrary.get(context).displayName(uri) }.getOrDefault("driver.zip") }
            val entry = withContext(Dispatchers.IO) {
                runCatching { context.contentResolver.openInputStream(uri)?.use { drivers.add(it, name) } }.getOrNull()
            }
            onMessage(
                when {
                    entry == null -> strNotDriver.format(name)
                    entry.missing.isNotEmpty() -> strCannotLoad.format(entry.name, entry.missing.joinToString())
                    else -> strDriverAdded.format(entry.name)
                },
            )
        }
    }
    val cheevosAccount = remember { Cheevos.Account(context) }
    var cheevosUser by remember { mutableStateOf(cheevosAccount.user.takeIf { cheevosAccount.loggedIn }) }
    var hardcore by remember { mutableStateOf(cheevosAccount.hardcore) }
    var showLogin by remember { mutableStateOf(false) }
    if (showLogin) {
        CheevosLogin(
            onDone = { user ->
                showLogin = false
                if (user != null) cheevosUser = user
            },
            onMessage = onMessage,
        )
    }
    var showFps by remember { mutableStateOf(settings.showFps) }
    var fpsDetail by remember { mutableStateOf(settings.fpsDetail) }
    var rumble by remember { mutableStateOf(settings.rumble) }
    var rewind by remember { mutableStateOf(settings.rewind) }
    var fastAudio by remember { mutableStateOf(settings.fastAudio) }
    var autoSave by remember { mutableStateOf(settings.autoSave) }
    var autoProfile by remember { mutableStateOf(settings.autoProfile) }
    var runahead by remember { mutableStateOf(settings.runahead) }
    var opacity by remember { mutableStateOf(touch.opacity) }
    var haptics by remember { mutableStateOf(touch.haptics) }
    var aim by remember { mutableStateOf(touch.aim) }
    var keys by remember { mutableStateOf(pad.map()) }
    var capturing by remember { mutableStateOf<Int?>(null) }
    val theme = remember { ThemeStore.get(context) }
    val c = AcTheme.colors

    fun setView(v: GameView) {
        settings.view = v
        view = v
    }

    LazyColumn(
        Modifier
            .fillMaxSize()
            .onPreviewKeyEvent { e ->
                // Remapping: the next key goes to the chosen button.
                val bit = capturing ?: return@onPreviewKeyEvent false
                val code = e.nativeKeyEvent.keyCode
                if (PadMapping.reserved(code)) return@onPreviewKeyEvent false
                if (e.type == KeyEventType.KeyDown && e.nativeKeyEvent.repeatCount == 0) {
                    pad.assign(bit, code)
                    keys = pad.map()
                    capturing = null
                }
                true
            },
        contentPadding = PaddingValues(start = 24.dp, end = 24.dp, top = 28.dp, bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "header") {
            Column {
                Text(stringResource(R.string.settings_title), style = AcTheme.type.title, color = c.text)
                Spacer(Modifier.height(4.dp))
                Text(stringResource(R.string.settings_subtitle), style = AcTheme.type.body, color = c.textSecondary)
            }
        }
        item(key = "tabs") {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (t in SettingsTab.entries) {
                    val label = when (t) {
                        SettingsTab.GENERAL -> R.string.settings_tab_general
                        SettingsTab.CONTROLS -> R.string.settings_tab_controls
                        SettingsTab.GAMES -> R.string.settings_tab_games
                    }
                    AcButton(
                        stringResource(label),
                        onClick = { tab = t; capturing = null },
                        style = if (t == tab) AcButtonStyle.Primary else AcButtonStyle.Secondary,
                        focusRequester = if (t == SettingsTab.GENERAL) primaryFocus else null,
                    )
                }
            }
        }

        when (tab) {
            SettingsTab.GENERAL -> {
                item(key = "appearance") { SectionTitle(stringResource(R.string.settings_appearance)) }
                item(key = "theme") {
                    Row(Modifier.widthIn(max = 720.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(stringResource(R.string.settings_theme), style = AcTheme.type.body, color = c.text)
                            Text(theme.state.value.active.name, style = AcTheme.type.label, color = c.textSecondary)
                        }
                        AcButton(stringResource(R.string.settings_open), icon = AcIcons.Palette, onClick = { showTheme = true })
                    }
                }
                item(key = "language") {
                    // Read again on every recreation: on Android 13+ it can also change in the system's settings.
                    var language by remember { mutableStateOf(AppLanguage.current(context)) }
                    Setting(
                        stringResource(R.string.settings_language),
                        language?.let(AppLanguage::nameOf) ?: stringResource(R.string.settings_language_system),
                    ) {
                        language = AppLanguage.next(language)
                        AppLanguage.choose(context, language)
                    }
                }
                item(key = "library") { SectionTitle(stringResource(R.string.settings_library)) }
                item(key = "covers") {
                    Setting(
                        stringResource(R.string.settings_auto_covers),
                        stringResource(if (autoCovers) R.string.options_on else R.string.options_off),
                        detail = stringResource(R.string.settings_auto_covers_hint),
                    ) {
                        settings.autoCovers = !settings.autoCovers
                        autoCovers = settings.autoCovers
                        if (autoCovers) {
                            coverScope.launch(Dispatchers.IO) { runCatching { GameLibrary.get(context).fetchCovers(games) } }
                        }
                    }
                }
                item(key = "folders") {
                    Column(Modifier.widthIn(max = 720.dp)) {
                        Text(stringResource(R.string.folders_watched), style = AcTheme.type.body, color = c.text)
                        Text(
                            stringResource(if (watchedFolders.isEmpty()) R.string.folders_none else R.string.folders_hint),
                            style = AcTheme.type.label,
                            color = c.textSecondary,
                        )
                    }
                }
                for (f in watchedFolders) {
                    item(key = "folder-${f.uri}") {
                        Row(Modifier.widthIn(max = 720.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Column(Modifier.weight(1f)) {
                                Text(f.name, style = AcTheme.type.body, color = c.text)
                                if (f.missing) Text(stringResource(R.string.folders_missing), style = AcTheme.type.label, color = c.textSecondary)
                            }
                            // Its games stay in the library.
                            AcButton(stringResource(R.string.folders_stop), style = AcButtonStyle.Secondary, onClick = { watched.remove(f.uri) })
                        }
                    }
                }
                if (watchedFolders.isNotEmpty()) {
                    item(key = "folders-scan") {
                        AcButton(stringResource(R.string.folders_scan_now), onClick = { Importer.get(context).rescan(announceNothing = true) })
                    }
                }
                item(key = "stream") { SectionTitle(stringResource(R.string.stream_section)) }
                item(key = "stream-join") {
                    var target by rememberSaveable { mutableStateOf("") }
                    Column(Modifier.widthIn(max = 720.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(stringResource(R.string.stream_hint), style = AcTheme.type.label, color = c.textSecondary)
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                            AcTextField(
                                target,
                                { target = it },
                                Modifier.weight(1f),
                                placeholder = stringResource(R.string.stream_address_hint),
                                capitalization = KeyboardCapitalization.None,
                            )
                            val bad = stringResource(R.string.stream_bad_address)
                            AcButton(stringResource(R.string.stream_watch), onClick = {
                                if (!StreamViewerActivity.open(context, target)) onMessage(bad)
                            })
                        }
                    }
                }
                item(key = "backup") { SectionTitle(stringResource(R.string.backup_title)) }
                item(key = "backup-now") {
                    Row(Modifier.widthIn(max = 720.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        AcButton(stringResource(R.string.backup_now), onClick = {
                            runCatching { backupTo.launch("AnyConsole-saves-" + java.text.SimpleDateFormat("yyyyMMdd-HHmm", java.util.Locale.US).format(java.util.Date()) + ".zip") }
                        })
                        AcButton(stringResource(R.string.backup_restore), onClick = {
                            runCatching { restoreFrom.launch(arrayOf("application/zip", "application/octet-stream", "*/*")) }
                        })
                    }
                }
                item(key = "backup-auto") {
                    val folder = backupFolder
                    Setting(
                        stringResource(R.string.backup_auto),
                        stringResource(if (folder != null) R.string.options_on else R.string.options_off),
                        detail = if (folder != null) {
                            val name = Uri.parse(folder).lastPathSegment?.substringAfterLast(':') ?: folder
                            val at = if (lastBackup > 0) {
                                android.text.format.DateUtils.getRelativeTimeSpanString(lastBackup).toString()
                            } else {
                                "—"
                            }
                            stringResource(R.string.backup_auto_on, name, at)
                        } else {
                            stringResource(R.string.backup_auto_hint)
                        },
                    ) {
                        if (backupFolder != null) {
                            settings.backupFolder = null
                            backupFolder = null
                        } else {
                            runCatching { pickBackupFolder.launch(null) }
                        }
                    }
                }
                item(key = "report") { SectionTitle(stringResource(R.string.report_title)) }
                item(key = "report-send") {
                    val chooser = stringResource(R.string.report_chooser)
                    val failed = stringResource(R.string.report_failed)
                    Column(Modifier.widthIn(max = 720.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(stringResource(R.string.report_hint), style = AcTheme.type.label, color = c.textSecondary)
                        AcButton(stringResource(R.string.report_send), onClick = {
                            coverScope.launch {
                                val file = withContext(Dispatchers.IO) { runCatching { ProblemReport.write(context) }.getOrNull() }
                                if (file == null || runCatching { ProblemReport.share(context, file, chooser) }.isFailure) onMessage(failed)
                            }
                        })
                    }
                }
                item(key = "cheevos") { SectionTitle(stringResource(R.string.cheevos_section)) }
                item(key = "cheevos-account") {
                    val user = cheevosUser
                    Row(Modifier.widthIn(max = 720.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(stringResource(R.string.cheevos_account), style = AcTheme.type.body, color = c.text)
                            Text(
                                if (user != null) stringResource(R.string.cheevos_logged_as, user) else stringResource(R.string.cheevos_logged_out),
                                style = AcTheme.type.label,
                                color = c.textSecondary,
                            )
                        }
                        if (user != null) {
                            AcButton(stringResource(R.string.cheevos_logout), onClick = {
                                cheevosAccount.logout()
                                cheevosUser = null
                            })
                        } else {
                            AcButton(stringResource(R.string.cheevos_login), onClick = { showLogin = true })
                        }
                    }
                }
                item(key = "cheevos-hardcore") {
                    Setting(
                        stringResource(R.string.cheevos_hardcore),
                        stringResource(if (hardcore) R.string.options_on else R.string.options_off),
                        detail = stringResource(R.string.cheevos_hardcore_hint),
                    ) {
                        cheevosAccount.hardcore = !cheevosAccount.hardcore
                        hardcore = cheevosAccount.hardcore
                    }
                }
                item(key = "gpu") { SectionTitle(stringResource(R.string.gpu_title)) }
                item(key = "gpu-active") {
                    // System driver first, then the added ones; a tap moves to the next.
                    val choices = listOf<String?>(null) + driverList.map { it.id }
                    val current = driverList.firstOrNull { it.id == activeDriver }?.name ?: stringResource(R.string.gpu_system)
                    Setting(stringResource(R.string.gpu_active), current, detail = stringResource(R.string.gpu_hint)) {
                        drivers.use(choices[(choices.indexOf(activeDriver) + 1) % choices.size])
                    }
                }
                item(key = "gpu-buttons") {
                    Row(Modifier.widthIn(max = 720.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        AcButton(stringResource(R.string.gpu_add), onClick = {
                            runCatching { pickDriver.launch(arrayOf("application/zip", "application/octet-stream", "*/*")) }
                        })
                        if (activeDriver != null) {
                            AcButton(stringResource(R.string.gpu_use_system), style = AcButtonStyle.Secondary, onClick = { drivers.use(null) })
                        }
                    }
                }
                for (d in driverList) {
                    item(key = "gpu-${d.id}") {
                        Row(Modifier.widthIn(max = 720.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Column(Modifier.weight(1f)) {
                                Text(d.name, style = AcTheme.type.body, color = c.text)
                                Text(
                                    listOf(d.version, android.text.format.Formatter.formatShortFileSize(context, d.size)).filter { it.isNotBlank() }.joinToString(" · "),
                                    style = AcTheme.type.label,
                                    color = c.textSecondary,
                                )
                                if (d.missing.isNotEmpty()) {
                                    Text(stringResource(R.string.gpu_missing, d.missing.joinToString()), style = AcTheme.type.label, color = c.textSecondary)
                                }
                            }
                            if (d.id == activeDriver) {
                                Text(stringResource(R.string.gpu_in_use), style = AcTheme.type.label, color = c.textSecondary)
                            } else {
                                AcButton(stringResource(R.string.gpu_use), onClick = { drivers.use(d.id) })
                            }
                            AcButton(stringResource(R.string.gpu_remove), style = AcButtonStyle.Danger, onClick = { drivers.remove(d.id) })
                        }
                    }
                }
                item(key = "image") { SectionTitle(stringResource(R.string.settings_image)) }
                item(key = "scale") {
                    Setting(stringResource(R.string.settings_scale), scaleLabel(view.scale)) { setView(view.copy(scale = view.scale.next())) }
                }
                item(key = "pixels") {
                    Setting(stringResource(R.string.settings_pixels), pixelsLabel(view.sharp)) { setView(view.copy(sharp = !view.sharp)) }
                }
                item(key = "aspect") {
                    Setting(stringResource(R.string.settings_aspect), aspectLabel(view.aspect)) { setView(view.copy(aspect = view.aspect.next())) }
                }
                item(key = "zoom") {
                    Setting(stringResource(R.string.settings_zoom), "${view.zoom}%") { setView(view.copy(zoom = nextZoom(view.zoom))) }
                }
                item(key = "align") {
                    Setting(stringResource(R.string.settings_align), alignLabel(view.align)) { setView(view.copy(align = view.align.next())) }
                }
                item(key = "effect") {
                    Setting(stringResource(R.string.settings_effect), effectLabel(view.effect)) { setView(view.copy(effect = view.effect.next())) }
                }
                item(key = "sound") {
                    Setting(stringResource(R.string.settings_sound), soundLabel(view.sound)) { setView(view.copy(sound = !view.sound)) }
                }
                item(key = "fps") {
                    Setting(stringResource(R.string.options_fps), stringResource(if (showFps) R.string.options_fps_on else R.string.options_fps_off)) {
                        settings.showFps = !settings.showFps
                        showFps = settings.showFps
                    }
                }
                item(key = "fps-detail") {
                    Setting(stringResource(R.string.options_fps_detail), stringResource(if (fpsDetail) R.string.options_fps_on else R.string.options_fps_off)) {
                        settings.fpsDetail = !settings.fpsDetail
                        fpsDetail = settings.fpsDetail
                    }
                }
                item(key = "autosave") {
                    Setting(stringResource(R.string.settings_autosave), stringResource(if (autoSave) R.string.options_on else R.string.options_off)) {
                        settings.autoSave = !settings.autoSave
                        autoSave = settings.autoSave
                    }
                }
                item(key = "auto-profile") {
                    Setting(stringResource(R.string.settings_auto_profile), stringResource(if (autoProfile) R.string.options_on else R.string.options_off)) {
                        settings.autoProfile = !settings.autoProfile
                        autoProfile = settings.autoProfile
                    }
                }
                item(key = "auto-profile-hint") { Hint(stringResource(R.string.settings_auto_profile_hint)) }
                item(key = "rewind") {
                    Setting(stringResource(R.string.options_rewind), stringResource(if (rewind) R.string.options_on else R.string.options_off)) {
                        settings.rewind = !settings.rewind
                        rewind = settings.rewind
                    }
                }
                item(key = "fast-audio") {
                    Setting(stringResource(R.string.options_fast_audio), stringResource(if (fastAudio) R.string.options_on else R.string.options_off)) {
                        settings.fastAudio = !settings.fastAudio
                        fastAudio = settings.fastAudio
                    }
                }
                item(key = "runahead") {
                    Setting(stringResource(R.string.options_runahead), runaheadLabel(runahead)) {
                        settings.runahead = (settings.runahead + 1) % (MAX_RUNAHEAD + 1)
                        runahead = settings.runahead
                    }
                }
                item(key = "runahead-hint") { Hint(stringResource(R.string.settings_runahead_hint)) }
                item(key = "ingame") { Hint(stringResource(R.string.settings_ingame)) }
            }

            SettingsTab.CONTROLS -> {
                item(key = "touch") { SectionTitle(stringResource(R.string.options_touch)) }
                item(key = "opacity") {
                    Setting(stringResource(R.string.options_opacity), "${(opacity * 100).roundToInt()}%") {
                        touch.opacity = touch.nextOpacity()
                        opacity = touch.opacity
                    }
                }
                item(key = "haptics") {
                    Setting(stringResource(R.string.options_haptics), stringResource(if (haptics) R.string.options_on else R.string.options_off)) {
                        touch.haptics = !touch.haptics
                        haptics = touch.haptics
                    }
                }
                item(key = "rumble") {
                    Setting(stringResource(R.string.options_rumble), stringResource(if (rumble) R.string.options_on else R.string.options_off)) {
                        settings.rumble = !settings.rumble
                        rumble = settings.rumble
                    }
                }
                item(key = "autohide") {
                    Setting(stringResource(R.string.settings_autohide), stringResource(if (autoHide) R.string.options_on else R.string.options_off)) {
                        settings.autoHideTouch = !settings.autoHideTouch
                        autoHide = settings.autoHideTouch
                    }
                }
                item(key = "aim-title") { SectionTitle(stringResource(R.string.touch_aim)) }
                item(key = "aim") {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        AimRows(aim, { touch.aim = it; aim = it }) { label, value, onClick -> Setting(label, value, onClick = onClick) }
                    }
                }
                padItems(keys, capturing, onCapture = { capturing = it }, onReset = {
                    pad.reset()
                    keys = pad.map()
                    capturing = null
                })
            }

            SettingsTab.GAMES -> gameItems(games, settings, onOpen = { gameId = it })
        }
    }
}

private fun LazyListScope.padItems(keys: Map<Int, Int>, capturing: Int?, onCapture: (Int) -> Unit, onReset: () -> Unit) {
    item(key = "pad") {
        Column {
            SectionTitle(stringResource(R.string.options_pad_remap))
            Text(stringResource(R.string.pad_hint), style = AcTheme.type.label, color = AcTheme.colors.textSecondary)
        }
    }
    for (bit in PadMapping.EDITABLE) {
        item(key = "pad/$bit") {
            val key = keys.entries.firstOrNull { it.value == bit }?.key
            val value = when {
                capturing == bit -> stringResource(R.string.pad_press)
                key == null -> stringResource(R.string.pad_none)
                else -> PadMapping.keyName(key)
            }
            Setting(padLabel(bit), value) { onCapture(bit) }
        }
    }
    item(key = "pad/reset") { AcButton(stringResource(R.string.pad_reset), onClick = onReset) }
}

private fun LazyListScope.gameItems(games: List<Game>, settings: AppSettings, onOpen: (String) -> Unit) {
    item(key = "games/hint") { Hint(stringResource(R.string.settings_games_hint)) }
    if (games.isEmpty()) {
        item(key = "games/empty") { Hint(stringResource(R.string.settings_games_empty)) }
        return
    }
    item(key = "games/own") {
        // Read once per visit to the tab: the game page comes back here recreating the list.
        val context = LocalContext.current
        val own = remember { settings.gamesWithOverrides() + CoreOptionStore.gamesWithOptions(context) }
        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            for (g in games.sortedBy { it.title.lowercase() }) {
                Setting(
                    g.title,
                    stringResource(if (g.id in own) R.string.game_own else R.string.game_general),
                    detail = Consoles.get(g.console).shortName,
                ) { onOpen(g.id) }
            }
        }
    }
}

/** What a game changes: each field cycles through Default and the values. */
@Composable
private fun GamePage(game: Game, onBack: () -> Unit, onMessage: (String) -> Unit, primaryFocus: FocusRequester?) {
    val context = LocalContext.current
    val settings = remember { AppSettings(context) }
    val base = remember { settings.view }
    var o by remember { mutableStateOf(settings.overrides(game.id)) }
    var coreCount by remember { mutableIntStateOf(CoreOptionStore.countForGame(context, game.id)) }
    val c = AcTheme.colors
    val restored = stringResource(R.string.game_restored)

    fun set(next: GameOverrides) {
        settings.setOverrides(game.id, next)
        o = next
    }

    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 24.dp, end = 24.dp, top = 20.dp, bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "back") { AcButton(stringResource(R.string.menu_back), onClick = onBack, focusRequester = primaryFocus) }
        item(key = "title") {
            Column {
                Text(game.title, style = AcTheme.type.title, color = c.text)
                Text(Consoles.get(game.console).fullName, style = AcTheme.type.label, color = c.textSecondary)
            }
        }
        item(key = "image") { SectionTitle(stringResource(R.string.settings_image)) }
        item(key = "scale") {
            Setting(stringResource(R.string.settings_scale), value(o.scale, base.scale) { scaleLabel(it) }) {
                set(o.copy(scale = cycle(o.scale, ImageScale.entries)))
            }
        }
        item(key = "pixels") {
            Setting(stringResource(R.string.settings_pixels), value(o.sharp, base.sharp) { pixelsLabel(it) }) {
                set(o.copy(sharp = cycle(o.sharp, listOf(false, true))))
            }
        }
        item(key = "aspect") {
            Setting(stringResource(R.string.settings_aspect), value(o.aspect, base.aspect) { aspectLabel(it) }) {
                set(o.copy(aspect = cycle(o.aspect, ImageAspect.entries)))
            }
        }
        item(key = "zoom") {
            Setting(stringResource(R.string.settings_zoom), value(o.zoom, base.zoom) { "$it%" }) {
                set(o.copy(zoom = cycle(o.zoom, ZOOMS)))
            }
        }
        item(key = "align") {
            Setting(stringResource(R.string.settings_align), value(o.align, base.align) { alignLabel(it) }) {
                set(o.copy(align = cycle(o.align, ImageAlign.entries)))
            }
        }
        item(key = "effect") {
            Setting(stringResource(R.string.settings_effect), value(o.effect, base.effect) { effectLabel(it) }) {
                set(o.copy(effect = cycle(o.effect, ImageEffect.entries)))
            }
        }
        item(key = "sound") {
            Setting(stringResource(R.string.settings_sound), value(o.sound, base.sound) { soundLabel(it) }) {
                set(o.copy(sound = cycle(o.sound, listOf(true, false))))
            }
        }
        item(key = "core") { SectionTitle(stringResource(R.string.options_core)) }
        item(key = "core/count") {
            Row(Modifier.widthIn(max = 720.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(stringResource(R.string.game_core_count, coreCount), Modifier.weight(1f), style = AcTheme.type.body, color = c.text)
                AcButton(stringResource(R.string.game_core_clear), enabled = coreCount > 0, onClick = {
                    CoreOptionStore.clearGame(context, game.id)
                    coreCount = 0
                })
            }
        }
        item(key = "core/hint") { Hint(stringResource(R.string.settings_ingame)) }
        item(key = "restore") {
            AcButton(stringResource(R.string.game_restore), style = AcButtonStyle.Danger, enabled = !o.isEmpty || coreCount > 0, onClick = {
                settings.clearOverrides(game.id)
                CoreOptionStore.clearGame(context, game.id)
                o = GameOverrides()
                coreCount = 0
                onMessage(restored)
            })
        }
    }
}

/** The game's value, or "Default (general value)". */
@Composable
private fun <T : Any> value(v: T?, default: T, label: @Composable (T) -> String): String =
    if (v == null) stringResource(R.string.game_default_value, label(default)) else label(v)

/** null (default) -> first value -> ... -> last -> null. */
internal fun <T : Any> cycle(current: T?, values: List<T>): T? = when (current) {
    null -> values.first()
    values.last() -> null
    else -> values[values.indexOf(current) + 1]
}

@Composable
internal fun scaleLabel(scale: ImageScale): String = stringResource(
    when (scale) {
        ImageScale.FIT -> R.string.scale_fit
        ImageScale.INTEGER -> R.string.scale_integer
        ImageScale.STRETCH -> R.string.scale_stretch
    },
)

@Composable
internal fun aspectLabel(aspect: ImageAspect): String = when (aspect) {
    ImageAspect.CORE -> stringResource(R.string.aspect_core)
    ImageAspect.SQUARE -> stringResource(R.string.aspect_square)
    else -> aspect.value
}

@Composable
internal fun effectLabel(effect: ImageEffect): String = stringResource(
    when (effect) {
        ImageEffect.NONE -> R.string.effect_none
        ImageEffect.SCANLINES -> R.string.effect_scanlines
        ImageEffect.LCD -> R.string.effect_lcd
    },
)

@Composable
internal fun alignLabel(align: ImageAlign): String = stringResource(
    when (align) {
        ImageAlign.CENTER -> R.string.align_center
        ImageAlign.TOP -> R.string.align_top
        ImageAlign.BOTTOM -> R.string.align_bottom
    },
)

@Composable
internal fun pixelsLabel(sharp: Boolean): String = stringResource(if (sharp) R.string.pixels_sharp else R.string.pixels_smooth)

@Composable
internal fun soundLabel(on: Boolean): String = stringResource(if (on) R.string.sound_on else R.string.sound_off)

@Composable
private fun SectionTitle(text: String) {
    Text(text, style = AcTheme.type.label, color = AcTheme.colors.textSecondary, modifier = Modifier.padding(top = 8.dp))
}

@Composable
private fun Hint(text: String) {
    Text(text, style = AcTheme.type.label, color = AcTheme.colors.textMuted, modifier = Modifier.widthIn(max = 720.dp))
}

/** Name on the left; the value is a button (cycles to the next one, or starts capture). */
@Composable
private fun Setting(label: String, value: String, detail: String? = null, onClick: () -> Unit) {
    Row(Modifier.widthIn(max = 720.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f)) {
            Text(label, style = AcTheme.type.body, color = AcTheme.colors.text)
            if (detail != null) Text(detail, style = AcTheme.type.label, color = AcTheme.colors.textSecondary)
        }
        AcButton(value, onClick = onClick)
    }
}
