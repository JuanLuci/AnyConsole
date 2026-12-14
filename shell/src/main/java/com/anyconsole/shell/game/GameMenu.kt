package com.anyconsole.shell.game

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.anyconsole.core.ICore
import com.anyconsole.shell.R
import com.anyconsole.shell.errors.text
import com.anyconsole.shell.cheevos.Cheevos
import com.anyconsole.shell.netplay.LocalAddresses
import com.anyconsole.shell.netplay.Mismatch
import com.anyconsole.shell.netplay.NetState
import com.anyconsole.shell.netplay.OptionDiff
import com.anyconsole.shell.netplay.stream.StreamState
import com.anyconsole.shell.profile.CoreOptionLayers
import com.anyconsole.shell.settings.GameView
import com.anyconsole.shell.settings.alignLabel
import com.anyconsole.shell.settings.aspectLabel
import com.anyconsole.shell.settings.effectLabel
import com.anyconsole.shell.settings.nextZoom
import com.anyconsole.shell.settings.pixelsLabel
import com.anyconsole.shell.settings.scaleLabel
import com.anyconsole.shell.touch.AimPrefs
import com.anyconsole.shell.ui.appearance.AcTextField
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.theme.AcTheme
import java.text.DateFormat
import kotlin.math.roundToInt
import java.util.Date

/** What the game menu can ask the game screen to do. */
interface GameMenuActions {
    fun resume()
    fun save(slot: Int)
    fun load(slot: Int)
    fun reset()
    fun toggleTouch()
    fun exit()
    fun openOptions()
    fun back()
    fun setCoreOption(key: String, value: String)
    /** Forgets the user's value for [key] where the menu saves, so the device profile's applies again. */
    fun autoCoreOption(key: String)
    fun resetCoreOptions()
    fun cycleScale()
    fun toggleSharp()
    /** Aspect ratio, zoom and position (the rest of [GameView] as it is). */
    fun setImage(view: GameView)
    /** Toggles "This game only" (turning it off clears what the game changed). */
    fun setPerGame(perGame: Boolean)
    fun cycleOpacity()
    fun toggleHaptics()
    fun editTouch()
    fun openPad()
    fun capturePad(bit: Int)
    fun resetPad()
    /** Next [PadMapping.Scope]: all games, this console, this game. */
    fun cyclePadScope()
    fun toggleHotkeys()
    /** Forgets the controller order: the next one to press something is player 1. */
    fun resetPlayers()
    /** Confirms the pending [SlotConfirm]. */
    fun confirmSlot()
    fun cancelConfirm()
    fun toggleFps()
    /** Frame time and battery in the counter. */
    fun toggleFpsDetail()
    /** Next speed from [SPEEDS] (fast-forward or slow motion). */
    fun cycleSpeed()
    fun toggleRumble()
    /** Pointing with the finger on this console (Wii, light gun). */
    fun togglePointer()
    /** Wii: next way of holding the remote (upright, sideways, Nunchuk, Classic), for this game. */
    fun cycleWiiRemote()
    /** Wii: the phone's motion as the remote's. */
    fun toggleWiiMotion()
    fun toggleRewind()
    /** Sound while fast-forwarding (pieces of it) or muted. */
    fun toggleFastAudio()
    /** Online multiplayer page: host, or join by address. */
    fun openNetplay()
    fun hostNetplay()
    /** "ip" or "ip:port". */
    fun joinNetplay(target: String)
    fun leaveNetplay()
    /** Host, connected: starts the game together from this device's state. */
    fun playNetplay()
    /** Stops playing together; the connection stays. */
    fun stopNetplayGame()
    /** Streaming mode: this device keeps running the game and a guest watches it and plays as another player. */
    fun startStream()
    fun stopStream()
    fun cycleRunahead()
    /** Undoes the last save or load. */
    fun undo()
    fun screenshot()
    fun openDiscs()
    fun setDisc(index: Int)
    fun openCheats()
    fun toggleCheat(index: Int)
    fun deleteCheat(index: Int)
    fun addCheat(name: String, code: String)
    /** Opens a libretro .cht file. */
    fun importCheats()
    /** Size of the whole on-screen controller, one of [com.anyconsole.shell.touch.TouchSettings.SIZES]. */
    fun cycleTouchSize()
    /** The on-screen controller fades out when nobody touches it. */
    fun toggleFade()
    /** The on-screen controller layout for this game only. */
    fun toggleOwnLayout()
    /** Saves this console's on-screen controller to a file. */
    fun exportTouch()
    fun importTouch()
    fun openExtras()
    fun addExtra(bits: Int)
    fun deleteExtra(index: Int)
    /** Aiming and sticks of the on-screen controller, and the gyro. */
    fun setAim(aim: AimPrefs)
    /** The game's achievements (RetroAchievements). */
    fun openCheevos()
}

/** Saving over a slot or loading one, waiting for the user to confirm. */
data class SlotConfirm(val slot: Int, val load: Boolean, val savedAt: Long)

/** Menu page: main, options, physical controller, discs or cheats. */
enum class MenuPage { MAIN, OPTIONS, PAD, DISCS, CHEATS, EXTRAS, CHEEVOS, NETPLAY }

/**
 * The online multiplayer page: the connection, the last address typed, whether this
 * device is the host and whether its core can play online (an old one only checks the connection).
 */
data class NetplayState(
    val state: NetState = NetState.Idle,
    val last: String = "",
    val host: Boolean = false,
    val canPlay: Boolean = false,
    /** Streaming mode (heavy consoles): independent of the connection above. */
    val stream: StreamState = StreamState.Idle,
    /** Whether this device can stream (the game has a picture to copy, and the core a sound tap). */
    val canStream: Boolean = false,
)

/** Combo buttons of the on-screen controller: the existing ones and the console's buttons to build one. */
data class ExtrasState(
    /** Name ("A+B") and bits of each combo. */
    val list: List<Pair<String, Int>> = emptyList(),
    /** The console's buttons (name, bit). */
    val buttons: List<Pair<String, Int>> = emptyList(),
)

/** The game's cheats; [supported] false if the core refused. */
data class CheatsState(val list: List<Cheat> = emptyList(), val supported: Boolean = true)

/** What the physical controller page shows. */
data class PadState(
    /** keyCode -> bit, as in [PadMapping.map]. */
    val map: Map<Int, Int> = PadMapping.DEFAULT,
    /** Button waiting for a key, or null. */
    val capturing: Int? = null,
    /** Where the remaps apply, and the levels that can be picked. */
    val scope: PadMapping.Scope = PadMapping.Scope.ALL,
    val scopes: List<PadMapping.Scope> = listOf(PadMapping.Scope.ALL),
    /** Select hotkeys enabled. */
    val hotkeys: Boolean = true,
    /** Each player's controller name, in order (player 1 first); null: free port. */
    val players: List<String?> = emptyList(),
)

/** What the options page shows. */
data class OptionsState(
    /** null while loading; empty if the core has no options. */
    val core: List<CoreOption>? = null,
    /** The core predates API 5 (doesn't list options). */
    val coreTooOld: Boolean = false,
    /** Where each core option comes from: what is automatic, and what can go back to it. */
    val coreLayers: CoreOptionLayers = CoreOptionLayers(),
    val opacity: Float = 1f,
    val haptics: Boolean = true,
    /** Video and audio in effect for this game. */
    val view: GameView = GameView(),
    /** Video and core option changes go to this game only. */
    val perGame: Boolean = false,
    /** FPS counter on the game screen. */
    val fps: Boolean = false,
    val fpsDetail: Boolean = false,
    val aim: AimPrefs = AimPrefs(),
    /** Current game speed (1 is normal). Not saved: each game starts at normal. */
    val speed: Float = 1f,
    /** Sound while fast-forwarding. */
    val fastAudio: Boolean = false,
    val rumble: Boolean = true,
    val rewind: Boolean = false,
    val runahead: Int = 0,
    val pointer: Boolean = false,
    /** Wii only (null elsewhere): how this game's remote is held. */
    val wiiRemote: WiiRemote? = null,
    val wiiMotion: Boolean = true,
    /** Size of the on-screen controller. */
    val touchSize: Float = 1f,
    val fade: Boolean = false,
    /** The on-screen controller has a layout for this game only. */
    val ownLayout: Boolean = false,
)

/** Menu speeds, in the order the button cycles through them. */
val SPEEDS = listOf(1f, 1.5f, 2f, 3f, 4f, 0.25f, 0.5f)

fun nextSpeed(speed: Float): Float = SPEEDS[(SPEEDS.indexOf(speed) + 1) % SPEEDS.size]

/** "Off", "1 frame", "2 frames". */
@Composable
fun runaheadLabel(frames: Int): String =
    if (frames <= 0) stringResource(R.string.options_off) else pluralStringResource(R.plurals.options_runahead_frames, frames, frames)

/** "Normal", "×2", "×0.5" ("×0,5" in Portuguese). */
@Composable
fun speedLabel(speed: Float): String =
    if (speed == 1f) stringResource(R.string.options_speed_normal) else "×" + java.text.DecimalFormat("0.##").format(speed)

/**
 * Game menu (game paused underneath): resume, save states, restart,
 * on-screen controller and exit. Navigated by touch, d-pad or controller.
 */
@Composable
fun GameMenu(
    page: MenuPage,
    slots: List<SaveStates.Slot>,
    canReset: Boolean,
    touchVisible: Boolean,
    options: OptionsState,
    pad: PadState,
    actions: GameMenuActions,
    confirm: SlotConfirm? = null,
    /** The game's discs; null if the core doesn't swap discs. */
    discs: Discs? = null,
    undo: SaveStates.Undo? = null,
    /** The core is API 7 (has cheats). */
    cheatsAvailable: Boolean = false,
    cheats: CheatsState = CheatsState(),
    extras: ExtrasState = ExtrasState(),
    /** The game has achievements (RetroAchievements). */
    cheevosAvailable: Boolean = false,
    /** The achievements page list; null while loading. */
    achievements: Cheevos.Achievements? = null,
    netplay: NetplayState = NetplayState(),
) {
    val c = AcTheme.colors
    val first = remember(page, confirm) { FocusRequester() }
    LaunchedEffect(page, confirm) { runCatching { first.requestFocus() } }
    // Each page starts at the top (one page's scroll doesn't carry to another).
    val scroll = key(page) { rememberScrollState() }
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f)),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            Modifier
                .widthIn(max = 520.dp)
                .background(c.surface, AcTheme.shapes.medium)
                .border(1.dp, c.line, AcTheme.shapes.medium)
                .verticalScroll(scroll)
                .padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            when (page) {
                MenuPage.OPTIONS -> return@Column OptionsPage(options, actions, first)
                MenuPage.PAD -> return@Column PadPage(pad, actions, first)
                MenuPage.DISCS -> return@Column DiscsPage(discs, actions, first)
                MenuPage.CHEATS -> return@Column CheatsPage(cheats, actions, first)
                MenuPage.EXTRAS -> return@Column ExtrasPage(extras, actions, first)
                MenuPage.CHEEVOS -> return@Column CheevosPage(achievements, actions, first)
                MenuPage.NETPLAY -> return@Column NetplayPage(netplay, actions, first)
                MenuPage.MAIN -> Unit
            }
            if (confirm != null) return@Column ConfirmSlot(confirm, actions, first)
            Text(stringResource(R.string.menu_paused), style = AcTheme.type.title, color = c.text)
            AcButton(
                stringResource(R.string.menu_resume),
                onClick = actions::resume,
                style = AcButtonStyle.Primary,
                focusRequester = first,
            )
            SlotRow(stringResource(R.string.menu_save), slots, enabled = { true }, onSlot = actions::save)
            SlotRow(stringResource(R.string.menu_load), slots, enabled = { !it.empty }, onSlot = actions::load)
            when (undo) {
                SaveStates.Undo.Load -> AcButton(stringResource(R.string.menu_undo_load), onClick = actions::undo)
                is SaveStates.Undo.Save -> AcButton(stringResource(R.string.menu_undo_save, undo.slot + 1), onClick = actions::undo)
                null -> Unit
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                AcButton(stringResource(R.string.menu_reset), onClick = actions::reset, enabled = canReset)
                AcButton(
                    stringResource(if (touchVisible) R.string.menu_hide_touch else R.string.menu_show_touch),
                    onClick = actions::toggleTouch,
                )
                AcButton(stringResource(R.string.menu_screenshot), onClick = actions::screenshot)
            }
            val multiDisc = discs != null && discs.count > 1
            if (multiDisc || cheatsAvailable || cheevosAvailable) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    if (multiDisc) AcButton(stringResource(R.string.menu_discs), onClick = actions::openDiscs)
                    if (cheatsAvailable) AcButton(stringResource(R.string.menu_cheats), onClick = actions::openCheats)
                    if (cheevosAvailable) AcButton(stringResource(R.string.menu_cheevos), onClick = actions::openCheevos)
                }
            }
            AcButton(stringResource(R.string.menu_netplay), onClick = actions::openNetplay)
            AcButton(stringResource(R.string.menu_options), onClick = actions::openOptions)
            AcButton(stringResource(R.string.menu_exit), onClick = actions::exit, style = AcButtonStyle.Danger)
        }
    }
}

@Composable
private fun OptionsPage(options: OptionsState, actions: GameMenuActions, first: FocusRequester) {
    val c = AcTheme.colors
    Text(stringResource(R.string.menu_options), style = AcTheme.type.title, color = c.text)
    AcButton(stringResource(R.string.menu_back), onClick = actions::back, style = AcButtonStyle.Primary, focusRequester = first)

    Text(stringResource(R.string.options_scope), style = AcTheme.type.label, color = c.textSecondary)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        AcButton(
            stringResource(R.string.options_scope_all),
            onClick = { actions.setPerGame(false) },
            style = if (options.perGame) AcButtonStyle.Secondary else AcButtonStyle.Primary,
        )
        AcButton(
            stringResource(R.string.options_scope_game),
            onClick = { actions.setPerGame(true) },
            style = if (options.perGame) AcButtonStyle.Primary else AcButtonStyle.Secondary,
        )
    }

    Text(stringResource(R.string.settings_image), style = AcTheme.type.label, color = c.textSecondary)
    OptionRow(stringResource(R.string.settings_scale), scaleLabel(options.view.scale), actions::cycleScale)
    OptionRow(stringResource(R.string.settings_pixels), pixelsLabel(options.view.sharp), actions::toggleSharp)
    val v = options.view
    OptionRow(stringResource(R.string.settings_aspect), aspectLabel(v.aspect)) { actions.setImage(v.copy(aspect = v.aspect.next())) }
    OptionRow(stringResource(R.string.settings_zoom), "${v.zoom}%") { actions.setImage(v.copy(zoom = nextZoom(v.zoom))) }
    OptionRow(stringResource(R.string.settings_align), alignLabel(v.align)) { actions.setImage(v.copy(align = v.align.next())) }
    OptionRow(stringResource(R.string.settings_effect), effectLabel(v.effect)) { actions.setImage(v.copy(effect = v.effect.next())) }
    OptionRow(
        stringResource(R.string.options_fps),
        stringResource(if (options.fps) R.string.options_fps_on else R.string.options_fps_off),
        actions::toggleFps,
    )
    if (options.fps) {
        OptionRow(
            stringResource(R.string.options_fps_detail),
            stringResource(if (options.fpsDetail) R.string.options_fps_on else R.string.options_fps_off),
            actions::toggleFpsDetail,
        )
    }
    OptionRow(stringResource(R.string.options_speed), speedLabel(options.speed), actions::cycleSpeed)
    OptionRow(
        stringResource(R.string.options_fast_audio),
        stringResource(if (options.fastAudio) R.string.options_on else R.string.options_off),
        actions::toggleFastAudio,
    )
    OptionRow(
        stringResource(R.string.options_rewind),
        stringResource(if (options.rewind) R.string.options_on else R.string.options_off),
        actions::toggleRewind,
    )
    OptionRow(stringResource(R.string.options_runahead), runaheadLabel(options.runahead), actions::cycleRunahead)
    OptionRow(
        stringResource(R.string.options_rumble),
        stringResource(if (options.rumble) R.string.options_on else R.string.options_off),
        actions::toggleRumble,
    )

    Text(stringResource(R.string.options_touch), style = AcTheme.type.label, color = c.textSecondary)
    OptionRow(stringResource(R.string.options_opacity), "${(options.opacity * 100).roundToInt()}%", actions::cycleOpacity)
    OptionRow(
        stringResource(R.string.options_haptics),
        stringResource(if (options.haptics) R.string.options_on else R.string.options_off),
        actions::toggleHaptics,
    )
    OptionRow(
        stringResource(R.string.options_pointer),
        stringResource(if (options.pointer) R.string.options_on else R.string.options_off),
        actions::togglePointer,
    )
    options.wiiRemote?.let { remote ->
        val held = when (remote) {
            WiiRemote.UPRIGHT -> R.string.wii_remote_upright
            WiiRemote.SIDEWAYS -> R.string.wii_remote_sideways
            WiiRemote.NUNCHUK -> R.string.wii_remote_nunchuk
            WiiRemote.CLASSIC -> R.string.wii_remote_classic
        }
        OptionRow(stringResource(R.string.wii_remote), stringResource(held), actions::cycleWiiRemote)
        OptionRow(
            stringResource(R.string.wii_motion),
            stringResource(
                when {
                    !options.wiiMotion -> R.string.options_off
                    remote.takesMotion -> R.string.options_on
                    else -> R.string.wii_motion_not_here
                },
            ),
            actions::toggleWiiMotion,
        )
    }
    OptionRow(stringResource(R.string.options_touch_size), "${(options.touchSize * 100).roundToInt()}%", actions::cycleTouchSize)
    OptionRow(
        stringResource(R.string.options_touch_fade),
        stringResource(if (options.fade) R.string.options_on else R.string.options_off),
        actions::toggleFade,
    )
    OptionRow(
        stringResource(R.string.options_touch_own),
        stringResource(if (options.ownLayout) R.string.options_on else R.string.options_off),
        actions::toggleOwnLayout,
    )
    AcButton(stringResource(R.string.options_edit_touch), onClick = actions::editTouch)
    AcButton(stringResource(R.string.options_touch_extras), onClick = actions::openExtras)
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        AcButton(stringResource(R.string.options_touch_export), onClick = actions::exportTouch)
        AcButton(stringResource(R.string.options_touch_import), onClick = actions::importTouch)
    }

    Text(stringResource(R.string.touch_aim), style = AcTheme.type.label, color = c.textSecondary)
    AimRows(options.aim, actions::setAim) { label, value, onClick -> OptionRow(label, value, onClick) }

    Text(stringResource(R.string.options_pad), style = AcTheme.type.label, color = c.textSecondary)
    AcButton(stringResource(R.string.options_pad_remap), onClick = actions::openPad)

    Text(stringResource(R.string.options_core), style = AcTheme.type.label, color = c.textSecondary)
    val core = options.core
    when {
        options.coreTooOld -> Text(stringResource(R.string.options_core_old), color = c.textSecondary)
        core == null -> Text("…", color = c.textSecondary)
        core.isEmpty() -> Text(stringResource(R.string.options_core_none), color = c.textSecondary)
        else -> {
            Text(stringResource(R.string.options_core_hint), style = AcTheme.type.label, color = c.textSecondary)
            for (o in core) {
                CoreOptionRow(
                    o,
                    automatic = options.coreLayers.isAutomatic(o.key, o.value),
                    canGoAutomatic = options.coreLayers.canGoAutomatic(o.key, options.perGame),
                    onClick = { actions.setCoreOption(o.key, o.next()) },
                    onAutomatic = { actions.autoCoreOption(o.key) },
                )
            }
            AcButton(stringResource(R.string.options_core_reset), onClick = actions::resetCoreOptions)
        }
    }
}

/** Asks before saving over a slot or loading one. Focus starts on Cancel. */
@Composable
private fun ConfirmSlot(confirm: SlotConfirm, actions: GameMenuActions, first: FocusRequester) {
    val c = AcTheme.colors
    val time = remember { DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT) }
    val n = confirm.slot + 1
    val at = time.format(Date(confirm.savedAt))
    Text(
        stringResource(if (confirm.load) R.string.menu_confirm_load_title else R.string.menu_confirm_save_title, n),
        style = AcTheme.type.title,
        color = c.text,
    )
    Text(
        stringResource(if (confirm.load) R.string.menu_confirm_load_body else R.string.menu_confirm_save_body, at),
        color = c.textSecondary,
    )
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        AcButton(stringResource(R.string.action_cancel), onClick = actions::cancelConfirm, focusRequester = first)
        AcButton(
            stringResource(if (confirm.load) R.string.menu_confirm_load else R.string.menu_confirm_save),
            onClick = actions::confirmSlot,
            style = if (confirm.load) AcButtonStyle.Primary else AcButtonStyle.Danger,
        )
    }
}

@Composable
private fun PadPage(pad: PadState, actions: GameMenuActions, first: FocusRequester) {
    val c = AcTheme.colors
    Text(stringResource(R.string.options_pad_remap), style = AcTheme.type.title, color = c.text)
    AcButton(stringResource(R.string.menu_back), onClick = actions::back, style = AcButtonStyle.Primary, focusRequester = first)
    if (pad.scopes.size > 1) {
        OptionRow(stringResource(R.string.pad_scope), padScopeLabel(pad.scope), actions::cyclePadScope)
    }
    Text(stringResource(R.string.pad_hint), style = AcTheme.type.label, color = c.textSecondary)
    for (bit in PadMapping.EDITABLE) {
        val key = pad.map.entries.firstOrNull { it.value == bit }?.key
        val value = when {
            pad.capturing == bit -> stringResource(R.string.pad_press)
            key == null -> stringResource(R.string.pad_none)
            else -> PadMapping.keyName(key)
        }
        OptionRow(padLabel(bit), value) { actions.capturePad(bit) }
    }
    AcButton(stringResource(R.string.pad_reset), onClick = actions::resetPad)

    OptionRow(
        stringResource(R.string.pad_hotkeys),
        stringResource(if (pad.hotkeys) R.string.options_on else R.string.options_off),
        actions::toggleHotkeys,
    )
    Text(stringResource(R.string.pad_hotkeys_hint), style = AcTheme.type.label, color = c.textSecondary)

    Text(stringResource(R.string.pad_players), style = AcTheme.type.title, color = c.text)
    if (pad.players.none { it != null }) {
        Text(stringResource(R.string.pad_players_none), style = AcTheme.type.label, color = c.textSecondary)
    }
    pad.players.forEachIndexed { i, name ->
        if (name != null) Text(stringResource(R.string.pad_player, i + 1, name), color = c.text)
    }
    Text(stringResource(R.string.pad_players_hint), style = AcTheme.type.label, color = c.textSecondary)
    AcButton(stringResource(R.string.pad_players_reset), onClick = actions::resetPlayers)
}

@Composable
private fun padScopeLabel(scope: PadMapping.Scope): String = stringResource(
    when (scope) {
        PadMapping.Scope.ALL -> R.string.pad_scope_all
        PadMapping.Scope.CONSOLE -> R.string.pad_scope_console
        PadMapping.Scope.GAME -> R.string.pad_scope_game
    },
)

@Composable
private fun DiscsPage(discs: Discs?, actions: GameMenuActions, first: FocusRequester) {
    val c = AcTheme.colors
    Text(stringResource(R.string.menu_discs), style = AcTheme.type.title, color = c.text)
    AcButton(stringResource(R.string.menu_back), onClick = actions::back, style = AcButtonStyle.Primary, focusRequester = first)
    if (discs == null) return
    Text(stringResource(R.string.discs_hint), style = AcTheme.type.label, color = c.textSecondary)
    discs.labels.forEachIndexed { i, label ->
        val name = label ?: stringResource(R.string.discs_n, i + 1)
        val current = i == discs.index
        AcButton(
            if (current) stringResource(R.string.discs_current, name) else name,
            onClick = { actions.setDisc(i) },
            enabled = !current,
        )
    }
}

@Composable
private fun CheatsPage(cheats: CheatsState, actions: GameMenuActions, first: FocusRequester) {
    val c = AcTheme.colors
    Text(stringResource(R.string.menu_cheats), style = AcTheme.type.title, color = c.text)
    AcButton(stringResource(R.string.menu_back), onClick = actions::back, style = AcButtonStyle.Primary, focusRequester = first)
    if (!cheats.supported) Text(stringResource(R.string.cheats_unsupported), style = AcTheme.type.label, color = c.textSecondary)
    if (cheats.list.isEmpty()) Text(stringResource(R.string.cheats_empty), style = AcTheme.type.label, color = c.textSecondary)
    cheats.list.forEachIndexed { i, cheat ->
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f)) {
                Text(cheat.name, color = c.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(cheat.code, style = AcTheme.type.label, color = c.textSecondary, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            AcButton(
                stringResource(if (cheat.enabled) R.string.options_on else R.string.options_off),
                onClick = { actions.toggleCheat(i) },
                style = if (cheat.enabled) AcButtonStyle.Primary else AcButtonStyle.Secondary,
            )
            AcButton(stringResource(R.string.cheats_delete), onClick = { actions.deleteCheat(i) }, style = AcButtonStyle.Danger)
        }
    }
    Text(stringResource(R.string.cheats_new), style = AcTheme.type.label, color = c.textSecondary)
    var name by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    AcTextField(name, { name = it }, Modifier.fillMaxWidth(), placeholder = stringResource(R.string.cheats_name))
    AcTextField(
        code,
        { code = it },
        Modifier.fillMaxWidth(),
        placeholder = stringResource(R.string.cheats_code),
        capitalization = KeyboardCapitalization.Characters,
    )
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        AcButton(
            stringResource(R.string.cheats_add),
            onClick = {
                actions.addCheat(name, code)
                name = ""
                code = ""
            },
            enabled = code.isNotBlank(),
        )
        AcButton(stringResource(R.string.cheats_import), onClick = actions::importCheats)
    }
}

@Composable
private fun NetplayPage(netplay: NetplayState, actions: GameMenuActions, first: FocusRequester) {
    val c = AcTheme.colors
    Text(stringResource(R.string.menu_netplay), style = AcTheme.type.title, color = c.text)
    AcButton(stringResource(R.string.menu_back), onClick = actions::back, style = AcButtonStyle.Primary, focusRequester = first)
    Text(stringResource(R.string.netplay_hint), style = AcTheme.type.label, color = c.textSecondary)
    StreamSection(netplay, actions)
    val s = netplay.state
    val status = when (s) {
        NetState.Idle -> null
        is NetState.Waiting -> stringResource(R.string.netplay_waiting)
        is NetState.Connecting -> stringResource(R.string.netplay_connecting, s.target)
        is NetState.Connected -> stringResource(R.string.netplay_connected, s.peer) + " · " +
            (s.pingMs?.let { stringResource(R.string.netplay_ping, it) } ?: stringResource(R.string.netplay_ping_wait))
        is NetState.Playing -> stringResource(R.string.netplay_playing, s.peer) + " · " +
            (s.pingMs?.let { stringResource(R.string.netplay_ping, it) } ?: stringResource(R.string.netplay_ping_wait))
        NetState.Unsupported -> stringResource(R.string.netplay_unsupported)
        is NetState.Refused -> stringResource(
            when (s.reason) {
                Mismatch.PROTOCOL -> R.string.netplay_refused_protocol
                Mismatch.CORE -> R.string.netplay_refused_core
                Mismatch.GAME -> R.string.netplay_refused_game
            },
            s.peer,
        )
        is NetState.Failed -> s.failure.text(LocalContext.current, R.string.netplay_failed)
        NetState.Closed -> stringResource(R.string.netplay_closed)
    }
    if (status != null) Text(status, color = c.text)
    if (s is NetState.Waiting) {
        if (s.addresses.isEmpty()) Text(stringResource(R.string.netplay_no_address), style = AcTheme.type.label, color = c.textSecondary)
        for (a in s.addresses) {
            val where = "${a.ip}:${s.port}"
            Text(
                stringResource(if (a.tailscale) R.string.netplay_addr_tailscale else R.string.netplay_addr_lan, where),
                color = c.text,
            )
        }
    }
    val (peer, optionDiffs) = when (s) {
        is NetState.Connected -> s.peer to s.optionDiffs
        is NetState.Playing -> s.peer to s.optionDiffs
        else -> "" to emptyList<OptionDiff>()
    }
    if (s is NetState.Playing && s.desyncFrame != null) {
        Text(stringResource(R.string.netplay_desync, s.desyncFrame), color = c.text)
        // Every option that differed in this game is a likely reason, even one changed back since.
        if (s.differed.isNotEmpty()) {
            val keys = s.differed.joinToString(", ") { OptionDiff.shorten(it, OptionDiff.KEY_MAX) }
            Text(stringResource(R.string.netplay_desync_options, keys), color = c.text)
        }
    } else if (optionDiffs.isNotEmpty()) {
        // A warning, never a refusal (a phone and a PC differ in some options by nature). The
        // first few, so a core with many doesn't push the buttons far down.
        Text(stringResource(R.string.netplay_options_differ, peer), color = c.text)
        for (d in optionDiffs.take(SHOWN_OPTION_DIFFS)) {
            Text(
                stringResource(
                    R.string.netplay_option_diff,
                    OptionDiff.shorten(d.key, OptionDiff.KEY_MAX),
                    OptionDiff.shorten(d.here, OptionDiff.VALUE_MAX),
                    OptionDiff.shorten(d.there, OptionDiff.VALUE_MAX),
                ),
                style = AcTheme.type.label,
                color = c.textSecondary,
            )
        }
        if (optionDiffs.size > SHOWN_OPTION_DIFFS) {
            Text(
                stringResource(R.string.netplay_options_more, optionDiffs.size - SHOWN_OPTION_DIFFS),
                style = AcTheme.type.label,
                color = c.textSecondary,
            )
        }
    }
    if (s is NetState.Connected) {
        when {
            !netplay.canPlay -> Text(stringResource(R.string.netplay_core_old), style = AcTheme.type.label, color = c.textSecondary)
            netplay.host -> AcButton(stringResource(R.string.netplay_play), onClick = actions::playNetplay, style = AcButtonStyle.Primary)
            else -> Text(stringResource(R.string.netplay_wait_host), style = AcTheme.type.label, color = c.textSecondary)
        }
    }
    if (s is NetState.Playing) {
        AcButton(stringResource(R.string.netplay_stop), onClick = actions::stopNetplayGame)
    }
    val busy = s is NetState.Waiting || s is NetState.Connecting || s is NetState.Connected ||
        s is NetState.Playing || s is NetState.Unsupported
    if (busy) {
        AcButton(stringResource(R.string.netplay_leave), onClick = actions::leaveNetplay, style = AcButtonStyle.Danger)
        return
    }
    AcButton(stringResource(R.string.netplay_host), onClick = actions::hostNetplay)
    var target by remember(netplay.last) { mutableStateOf(netplay.last) }
    AcTextField(target, { target = it }, Modifier.fillMaxWidth(), placeholder = stringResource(R.string.netplay_address))
    AcButton(
        stringResource(R.string.netplay_join),
        onClick = { actions.joinNetplay(target) },
        enabled = LocalAddresses.parseTarget(target) != null,
    )
}

/** How many of the core options that differ the online page lists; the rest are counted. */
private const val SHOWN_OPTION_DIFFS = 3

/** Streaming mode, for consoles too heavy to run on both devices: the guest only watches and sends its pad. */
@Composable
private fun StreamSection(netplay: NetplayState, actions: GameMenuActions) {
    val c = AcTheme.colors
    if (!netplay.canStream) return
    Text(stringResource(R.string.stream_section), style = AcTheme.type.body, color = c.text)
    Text(stringResource(R.string.stream_host_hint), style = AcTheme.type.label, color = c.textSecondary)
    when (val s = netplay.stream) {
        StreamState.Idle, StreamState.Closed -> {
            if (s == StreamState.Closed) Text(stringResource(R.string.stream_ended), color = c.text)
            AcButton(stringResource(R.string.stream_start), onClick = actions::startStream)
        }
        is StreamState.Failed -> {
            Text(s.failure.text(LocalContext.current, R.string.stream_failed), color = c.text)
            AcButton(stringResource(R.string.stream_start), onClick = actions::startStream)
        }
        is StreamState.Waiting -> {
            Text(stringResource(R.string.netplay_waiting), color = c.text)
            if (s.addresses.isEmpty()) Text(stringResource(R.string.netplay_no_address), style = AcTheme.type.label, color = c.textSecondary)
            for (a in s.addresses) {
                Text(
                    stringResource(if (a.tailscale) R.string.netplay_addr_tailscale else R.string.netplay_addr_lan, "${a.ip}:${s.port}"),
                    color = c.text,
                )
            }
            AcButton(stringResource(R.string.stream_stop), onClick = actions::stopStream, style = AcButtonStyle.Danger)
        }
        is StreamState.Streaming -> {
            Text(stringResource(R.string.stream_streaming, s.guest), color = c.text)
            AcButton(stringResource(R.string.stream_stop), onClick = actions::stopStream, style = AcButtonStyle.Danger)
        }
    }
}

@Composable
private fun CheevosPage(list: Cheevos.Achievements?, actions: GameMenuActions, first: FocusRequester) {
    val c = AcTheme.colors
    Text(stringResource(R.string.menu_cheevos), style = AcTheme.type.title, color = c.text)
    AcButton(stringResource(R.string.menu_back), onClick = actions::back, style = AcButtonStyle.Primary, focusRequester = first)
    if (list == null) return Text(stringResource(R.string.cheevos_loading), style = AcTheme.type.label, color = c.textSecondary)
    if (list.items.isEmpty()) return Text(stringResource(R.string.cheevos_none), style = AcTheme.type.label, color = c.textSecondary)
    Text(
        stringResource(R.string.cheevos_summary, list.unlocked, list.items.size, list.points, list.total) +
            if (list.hardcore) stringResource(R.string.cheevos_hardcore_tag) else "",
        style = AcTheme.type.label,
        color = c.textSecondary,
    )
    for (item in list.items) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(if (item.unlocked) "🏆" else "🔒", color = c.text)
            Column(Modifier.weight(1f)) {
                Text(item.title, color = if (item.unlocked) c.text else c.textSecondary, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(item.description, style = AcTheme.type.label, color = c.textSecondary, maxLines = 3, overflow = TextOverflow.Ellipsis)
                if (!item.unlocked && item.progress.isNotEmpty()) {
                    Text(item.progress, style = AcTheme.type.label, color = c.textMuted)
                }
            }
            Text(stringResource(R.string.cheevos_points, item.points), style = AcTheme.type.label, color = c.textSecondary)
        }
    }
}

/** Name of an [ICore] button in the physical controller editor. */
@Composable
internal fun padLabel(bit: Int): String = when (bit) {
    ICore.BUTTON_A -> stringResource(R.string.pad_a)
    ICore.BUTTON_B -> stringResource(R.string.pad_b)
    ICore.BUTTON_X -> stringResource(R.string.pad_x)
    ICore.BUTTON_Y -> stringResource(R.string.pad_y)
    ICore.BUTTON_UP -> stringResource(R.string.pad_up)
    ICore.BUTTON_DOWN -> stringResource(R.string.pad_down)
    ICore.BUTTON_LEFT -> stringResource(R.string.pad_left)
    ICore.BUTTON_RIGHT -> stringResource(R.string.pad_right)
    ICore.BUTTON_L1 -> "L1"
    ICore.BUTTON_R1 -> "R1"
    ICore.BUTTON_L2 -> "L2"
    ICore.BUTTON_R2 -> "R2"
    ICore.BUTTON_L3 -> "L3"
    ICore.BUTTON_R3 -> "R3"
    ICore.BUTTON_START -> "Start"
    PadMapping.FAST_FORWARD -> stringResource(R.string.pad_fast_forward)
    else -> "Select"
}

/**
 * The aiming rows, in the game menu and in settings ([row] draws each
 * one in that screen's style).
 */
@Composable
fun AimRows(aim: AimPrefs, set: (AimPrefs) -> Unit, row: @Composable (String, String, () -> Unit) -> Unit) {
    val on = stringResource(R.string.options_fps_on)
    val off = stringResource(R.string.options_fps_off)
    fun onOff(v: Boolean) = if (v) on else off
    // The app's language, which on Android 10 to 12 isn't always the phone's.
    val locale = LocalConfiguration.current.locales[0]
    row(stringResource(R.string.touch_look), onOff(aim.look)) { set(aim.copy(look = !aim.look)) }
    row(stringResource(R.string.touch_left_anywhere), onOff(aim.leftAnywhere)) { set(aim.copy(leftAnywhere = !aim.leftAnywhere)) }
    row(stringResource(R.string.touch_look_sens), AimPrefs.sensitivityLabel(aim.sensitivity, locale)) { set(aim.nextSensitivity()) }
    row(stringResource(R.string.touch_look_vertical), AimPrefs.sensitivityLabel(aim.verticalRatio, locale)) { set(aim.nextVertical()) }
    row(stringResource(R.string.touch_look_curve), curveLabel(aim.curve)) { set(aim.nextCurve()) }
    row(stringResource(R.string.touch_invert_y), onOff(aim.invertY)) { set(aim.copy(invertY = !aim.invertY)) }
    row(stringResource(R.string.touch_anti_deadzone), AimPrefs.percentLabel(aim.antiDeadzone)) { set(aim.nextDeadzone()) }
    row(stringResource(R.string.touch_gyro), onOff(aim.gyro)) { set(aim.copy(gyro = !aim.gyro)) }
    if (aim.gyro) {
        row(stringResource(R.string.touch_gyro_sens), AimPrefs.sensitivityLabel(aim.gyroSensitivity, locale)) { set(aim.nextGyroSensitivity()) }
    }
    row(stringResource(R.string.touch_tilt), onOff(aim.tilt)) { set(aim.copy(tilt = !aim.tilt)) }
    Text(stringResource(R.string.touch_aim_hint), style = AcTheme.type.label, color = AcTheme.colors.textSecondary)
}

/** Linear, smooth, strong ([AimPrefs.CURVES]). */
@Composable
private fun curveLabel(curve: Float): String = stringResource(
    when (AimPrefs.CURVES.indexOf(curve)) {
        1 -> R.string.touch_curve_soft
        2 -> R.string.touch_curve_strong
        else -> R.string.touch_curve_linear
    },
)

/** Combo buttons: the existing ones (delete) and building a new one by checking buttons. */
@Composable
private fun ExtrasPage(extras: ExtrasState, actions: GameMenuActions, first: FocusRequester) {
    val c = AcTheme.colors
    Text(stringResource(R.string.options_touch_extras), style = AcTheme.type.title, color = c.text)
    AcButton(stringResource(R.string.menu_back), onClick = actions::back, style = AcButtonStyle.Primary, focusRequester = first)
    Text(stringResource(R.string.extras_hint), style = AcTheme.type.label, color = c.textSecondary)
    extras.list.forEachIndexed { i, (label, _) ->
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(label, Modifier.weight(1f), color = c.text)
            AcButton(stringResource(R.string.cheats_delete), onClick = { actions.deleteExtra(i) }, style = AcButtonStyle.Danger)
        }
    }
    Text(stringResource(R.string.extras_new), style = AcTheme.type.label, color = c.textSecondary)
    var picked by remember { mutableStateOf(0) }
    // The buttons in rows of four, lit when checked.
    for (row in extras.buttons.chunked(4)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((label, bit) in row) {
                val on = picked and bit != 0
                AcButton(
                    label,
                    onClick = { picked = picked xor bit },
                    style = if (on) AcButtonStyle.Primary else AcButtonStyle.Secondary,
                )
            }
        }
    }
    AcButton(
        stringResource(R.string.extras_add),
        onClick = {
            actions.addExtra(picked)
            picked = 0
        },
        enabled = Integer.bitCount(picked) >= 1,
    )
}

/** Name on the left; the value is a button that cycles to the next one. */
@Composable
private fun OptionRow(label: String, value: String, onClick: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(label, Modifier.weight(1f), color = AcTheme.colors.text)
        AcButton(value, onClick = onClick)
    }
}

/** A core option; says when the device profile picked the value, and offers to go back to it. */
@Composable
private fun CoreOptionRow(o: CoreOption, automatic: Boolean, canGoAutomatic: Boolean, onClick: () -> Unit, onAutomatic: () -> Unit) {
    val c = AcTheme.colors
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f)) {
            Text(o.desc, color = c.text)
            if (automatic) Text(stringResource(R.string.options_core_automatic), style = AcTheme.type.label, color = c.textSecondary)
        }
        if (canGoAutomatic) AcButton(stringResource(R.string.options_core_back_automatic), onClick = onAutomatic)
        AcButton(o.value, onClick = onClick)
    }
}

/** Thumbnail of the screen saved in the slot (empty: just the space, so the row doesn't jump). */
@Composable
private fun SlotThumb(slot: SaveStates.Slot) {
    val image = remember(slot.thumb, slot.savedAt) {
        slot.thumb?.let { runCatching { BitmapFactory.decodeFile(it.path)?.asImageBitmap() }.getOrNull() }
    }
    val box = Modifier
        .size(width = 72.dp, height = 48.dp)
        .background(AcTheme.colors.surfaceRaised, AcTheme.shapes.small)
    if (image == null) {
        Box(box)
    } else {
        Image(image, contentDescription = null, modifier = box, contentScale = ContentScale.Fit)
    }
}

@Composable
private fun SlotRow(title: String, slots: List<SaveStates.Slot>, enabled: (SaveStates.Slot) -> Boolean, onSlot: (Int) -> Unit) {
    val c = AcTheme.colors
    val time = remember { DateFormat.getTimeInstance(DateFormat.SHORT) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(title, style = AcTheme.type.label, color = c.textSecondary)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (s in slots) {
                val label = "${s.index + 1}" + (s.savedAt?.let { " · " + time.format(Date(it)) } ?: "")
                Column(verticalArrangement = Arrangement.spacedBy(4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    SlotThumb(s)
                    AcButton(label, onClick = { onSlot(s.index) }, enabled = enabled(s))
                }
            }
        }
    }
}
