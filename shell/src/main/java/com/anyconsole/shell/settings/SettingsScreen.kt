package com.anyconsole.shell.settings

import androidx.activity.compose.BackHandler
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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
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
import com.anyconsole.shell.game.PadMapping
import com.anyconsole.shell.game.padLabel
import com.anyconsole.shell.touch.TouchSettings
import com.anyconsole.shell.ui.appearance.ThemeScreen
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.theme.AcTheme
import com.anyconsole.shell.ui.theme.ThemeStore
import kotlin.math.roundToInt

/**
 * Opções do app, no menu inicial: tema (abre a tela de paletas), controle na
 * tela e controle físico. O que depende do jogo (opções do core, posição dos
 * botões) fica no menu do jogo.
 */
@Composable
fun SettingsScreen(onMessage: (String) -> Unit, primaryFocus: FocusRequester?) {
    val context = LocalContext.current
    var showTheme by rememberSaveable { mutableStateOf(false) }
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

    val touch = remember { TouchSettings(context) }
    val pad = remember { PadMapping(context) }
    var opacity by remember { mutableStateOf(touch.opacity) }
    var haptics by remember { mutableStateOf(touch.haptics) }
    var keys by remember { mutableStateOf(pad.map()) }
    var capturing by remember { mutableStateOf<Int?>(null) }
    val theme = remember { ThemeStore.get(context) }
    val c = AcTheme.colors

    LazyColumn(
        Modifier
            .fillMaxSize()
            .onPreviewKeyEvent { e ->
                // Remapeando: a próxima tecla vai pro botão escolhido.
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

        item(key = "appearance") { SectionTitle(stringResource(R.string.settings_appearance)) }
        item(key = "theme") {
            Row(Modifier.widthIn(max = 720.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(stringResource(R.string.settings_theme), style = AcTheme.type.body, color = c.text)
                    Text(theme.state.value.active.name, style = AcTheme.type.label, color = c.textSecondary)
                }
                AcButton(
                    stringResource(R.string.settings_open),
                    icon = AcIcons.Palette,
                    onClick = { showTheme = true },
                    style = AcButtonStyle.Primary,
                    focusRequester = primaryFocus,
                )
            }
        }

        item(key = "touch") { SectionTitle(stringResource(R.string.options_touch)) }
        item(key = "opacity") {
            Setting(stringResource(R.string.options_opacity), "${(opacity * 100).roundToInt()}%") {
                touch.opacity = touch.nextOpacity()
                opacity = touch.opacity
            }
        }
        item(key = "haptics") {
            Setting(
                stringResource(R.string.options_haptics),
                stringResource(if (haptics) R.string.options_on else R.string.options_off),
            ) {
                touch.haptics = !touch.haptics
                haptics = touch.haptics
            }
        }

        item(key = "pad") {
            Column {
                SectionTitle(stringResource(R.string.options_pad_remap))
                Text(stringResource(R.string.pad_hint), style = AcTheme.type.label, color = c.textSecondary)
            }
        }
        for (bit in PadMapping.BUTTONS) {
            item(key = "pad/$bit") {
                val key = keys.entries.firstOrNull { it.value == bit }?.key
                val value = when {
                    capturing == bit -> stringResource(R.string.pad_press)
                    key == null -> stringResource(R.string.pad_none)
                    else -> PadMapping.keyName(key)
                }
                Setting(padLabel(bit), value) { capturing = bit }
            }
        }
        item(key = "pad/reset") {
            AcButton(stringResource(R.string.pad_reset), onClick = {
                pad.reset()
                keys = pad.map()
                capturing = null
            })
        }

        item(key = "ingame") {
            Text(
                stringResource(R.string.settings_ingame),
                style = AcTheme.type.label,
                color = c.textMuted,
                modifier = Modifier.widthIn(max = 720.dp),
            )
        }
    }
}

@Composable
private fun SectionTitle(text: String) {
    Text(text, style = AcTheme.type.label, color = AcTheme.colors.textSecondary, modifier = Modifier.padding(top = 8.dp))
}

/** Nome à esquerda; o valor é um botão (passa pro próximo, ou começa a captura). */
@Composable
private fun Setting(label: String, value: String, onClick: () -> Unit) {
    Row(Modifier.widthIn(max = 720.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(label, Modifier.weight(1f), style = AcTheme.type.body, color = AcTheme.colors.text)
        AcButton(value, onClick = onClick)
    }
}
