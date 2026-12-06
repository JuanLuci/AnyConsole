package com.anyconsole.shell.game

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.R
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.theme.AcTheme
import java.text.DateFormat
import java.util.Date

/** O que o menu do jogo pode pedir à tela de jogo. */
interface GameMenuActions {
    fun resume()
    fun save(slot: Int)
    fun load(slot: Int)
    fun reset()
    fun toggleTouch()
    fun exit()
}

/**
 * Menu do jogo (jogo pausado por baixo): continuar, save states, reiniciar,
 * controle na tela e sair. Navega com toque, direcional ou controle.
 */
@Composable
fun GameMenu(
    slots: List<SaveStates.Slot>,
    canReset: Boolean,
    touchVisible: Boolean,
    actions: GameMenuActions,
) {
    val c = AcTheme.colors
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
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
                .verticalScroll(rememberScrollState())
                .padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(stringResource(R.string.menu_paused), style = AcTheme.type.title, color = c.text)
            AcButton(
                stringResource(R.string.menu_resume),
                onClick = actions::resume,
                style = AcButtonStyle.Primary,
                focusRequester = first,
            )
            SlotRow(stringResource(R.string.menu_save), slots, enabled = { true }, onSlot = actions::save)
            SlotRow(stringResource(R.string.menu_load), slots, enabled = { !it.empty }, onSlot = actions::load)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                AcButton(stringResource(R.string.menu_reset), onClick = actions::reset, enabled = canReset)
                AcButton(
                    stringResource(if (touchVisible) R.string.menu_hide_touch else R.string.menu_show_touch),
                    onClick = actions::toggleTouch,
                )
            }
            AcButton(stringResource(R.string.menu_exit), onClick = actions::exit, style = AcButtonStyle.Danger)
        }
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
                AcButton(label, onClick = { onSlot(s.index) }, enabled = enabled(s))
            }
        }
    }
}
