package com.anyconsole.shell.ui.appearance

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.R
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcDialog
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.components.FocusSurface
import com.anyconsole.shell.ui.theme.AcMotion
import com.anyconsole.shell.ui.theme.AcTheme
import com.anyconsole.shell.ui.theme.Palette
import com.anyconsole.shell.ui.theme.Presets
import com.anyconsole.shell.ui.theme.ThemeStore

private val CARD_W = 168.dp
private val CARD_H = 96.dp

/** What the editor opens: a user palette, or a new one based on another. */
private data class EditTarget(val start: Palette, val defaultName: String)

/**
 * "Theme" screen: built-in palettes and the user's. Picking one applies it
 * right away, across the whole app. The top bar acts on the palette in use
 * (customize, edit, delete, reset to default); Y on a card opens the editor.
 */
@Composable
fun ThemeScreen(
    store: ThemeStore,
    onMessage: (String) -> Unit,
    modifier: Modifier = Modifier,
    primaryFocus: FocusRequester? = null,
) {
    val context = LocalContext.current
    val state by store.state.collectAsState()
    var editing by remember { mutableStateOf<EditTarget?>(null) }
    var confirmDelete by remember { mutableStateOf<Palette?>(null) }

    // New palette (or copy of a built-in one): starts from the colors of [base].
    fun startNew(base: Palette) {
        val n = store.nextNumber { context.getString(R.string.theme_default_name, it) }
        editing = EditTarget(base.copy(id = "", name = ""), context.getString(R.string.theme_default_name, n))
    }
    fun startEdit(p: Palette) {
        if (p.isPreset) startNew(p) else editing = EditTarget(p, p.name)
    }
    val strSaved = stringResource(R.string.theme_saved)
    val strDeleted = stringResource(R.string.theme_deleted)

    AnimatedContent(
        targetState = editing,
        transitionSpec = { fadeIn(tween(AcMotion.SCREEN_FADE_MS)) togetherWith fadeOut(tween(AcMotion.SCREEN_FADE_MS)) },
        label = "themeEditor",
        modifier = modifier,
    ) { target ->
        if (target != null) {
            PaletteEditor(
                initial = target.start,
                defaultName = target.defaultName,
                onSave = { p ->
                    val saved = store.save(p)
                    editing = null
                    onMessage(strSaved.format(saved.name))
                },
                onCancel = { editing = null },
            )
        } else {
            PaletteList(
                state = state,
                onApply = { store.apply(it.id) },
                onEdit = ::startEdit,
                onNew = { startNew(state.active) },
                onDelete = { confirmDelete = it },
                onReset = { store.apply(Presets.default.id) },
                primaryFocus = primaryFocus,
            )
        }
    }

    confirmDelete?.let { p ->
        AcDialog(title = stringResource(R.string.theme_delete_title, p.name), onDismiss = { confirmDelete = null }) {
            Text(stringResource(R.string.theme_delete_body), style = AcTheme.type.body, color = AcTheme.colors.textSecondary)
            Spacer(Modifier.height(20.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                AcButton(
                    stringResource(R.string.theme_delete),
                    icon = AcIcons.Trash,
                    style = AcButtonStyle.Danger,
                    onClick = {
                        confirmDelete = null
                        store.delete(p.id)
                        onMessage(strDeleted.format(p.name))
                    },
                )
                AcButton(stringResource(R.string.action_cancel), onClick = { confirmDelete = null })
            }
        }
    }
}

@Composable
private fun PaletteList(
    state: ThemeStore.State,
    onApply: (Palette) -> Unit,
    onEdit: (Palette) -> Unit,
    onNew: () -> Unit,
    onDelete: (Palette) -> Unit,
    onReset: () -> Unit,
    primaryFocus: FocusRequester?,
) {
    val c = AcTheme.colors
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(top = 28.dp, bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item(key = "header") {
            Column(Modifier.padding(horizontal = 24.dp)) {
                Text(stringResource(R.string.theme_title), style = AcTheme.type.title, color = c.text)
                Spacer(Modifier.height(4.dp))
                Text(
                    stringResource(R.string.theme_subtitle),
                    style = AcTheme.type.body,
                    color = c.textSecondary,
                    modifier = Modifier.widthIn(max = 560.dp),
                )
            }
        }
        item(key = "active") {
            ActiveBar(state.active, onEdit, onDelete, onReset, primaryFocus)
        }
        item(key = "presets") {
            Section(stringResource(R.string.theme_presets)) {
                items(Presets.all, key = { it.id }) { p ->
                    PaletteCard(p, active = p.id == state.active.id, onApply = { onApply(p) }, onEdit = { onEdit(p) })
                }
            }
        }
        item(key = "custom") {
            Section(stringResource(R.string.theme_yours)) {
                item(key = "new") { NewPaletteCard(onNew) }
                items(state.custom, key = { it.id }) { p ->
                    PaletteCard(p, active = p.id == state.active.id, onApply = { onApply(p) }, onEdit = { onEdit(p) })
                }
            }
        }
    }
}

/** Palette in use, with the actions that apply to it. */
@Composable
private fun ActiveBar(
    active: Palette,
    onEdit: (Palette) -> Unit,
    onDelete: (Palette) -> Unit,
    onReset: () -> Unit,
    primaryFocus: FocusRequester?,
) {
    val c = AcTheme.colors
    Row(
        Modifier
            .padding(horizontal = 24.dp)
            .fillMaxWidth()
            .background(c.surface, AcTheme.shapes.medium)
            .border(1.dp, c.line, AcTheme.shapes.medium)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        PaletteThumb(active, Modifier.size(96.dp, 54.dp).clip(AcTheme.shapes.small))
        Column(Modifier.weight(1f)) {
            Text(stringResource(R.string.theme_using).uppercase(), style = AcTheme.type.overline, color = c.textSecondary)
            Text(paletteName(active), style = AcTheme.type.heading, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            AcButton(
                stringResource(if (active.isPreset) R.string.theme_customize else R.string.theme_edit),
                icon = AcIcons.Palette,
                style = AcButtonStyle.Primary,
                onClick = { onEdit(active) },
                focusRequester = primaryFocus,
            )
            if (!active.isPreset) {
                AcButton(stringResource(R.string.theme_delete), icon = AcIcons.Trash, style = AcButtonStyle.Danger, onClick = { onDelete(active) })
            }
            if (active.id != Presets.default.id) {
                AcButton(stringResource(R.string.theme_reset), icon = AcIcons.Refresh, onClick = onReset)
            }
        }
    }
}

@Composable
private fun Section(title: String, content: androidx.compose.foundation.lazy.LazyListScope.() -> Unit) {
    Column {
        Text(title, style = AcTheme.type.heading, color = AcTheme.colors.text, modifier = Modifier.padding(horizontal = 24.dp))
        // Padding around so the focus outline and the scale-up aren't clipped.
        LazyRow(
            contentPadding = PaddingValues(horizontal = 24.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(18.dp),
            content = content,
        )
    }
}

@Composable
private fun PaletteCard(palette: Palette, active: Boolean, onApply: () -> Unit, onEdit: () -> Unit) {
    val c = AcTheme.colors
    Column(Modifier.width(CARD_W)) {
        FocusSurface(onClick = onApply, selected = active, onSecondary = onEdit) {
            PaletteThumb(
                palette,
                Modifier
                    .size(CARD_W, CARD_H)
                    .clip(AcTheme.shapes.medium)
                    .border(1.dp, c.line, AcTheme.shapes.medium),
            )
        }
        Spacer(Modifier.height(10.dp))
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (active) Icon(AcIcons.Check, contentDescription = null, tint = c.text, modifier = Modifier.size(14.dp))
            Text(
                paletteName(palette),
                style = AcTheme.type.label,
                color = if (active) c.text else c.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun NewPaletteCard(onClick: () -> Unit) {
    val c = AcTheme.colors
    Column(Modifier.width(CARD_W)) {
        FocusSurface(onClick = onClick) {
            Box(
                Modifier
                    .size(CARD_W, CARD_H)
                    .border(1.dp, c.line, AcTheme.shapes.medium),
                contentAlignment = Alignment.Center,
            ) {
                Icon(AcIcons.Add, contentDescription = null, tint = c.textSecondary, modifier = Modifier.size(24.dp))
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(stringResource(R.string.theme_new), style = AcTheme.type.label, color = c.textSecondary)
    }
}
