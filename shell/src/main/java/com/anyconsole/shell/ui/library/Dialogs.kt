package com.anyconsole.shell.ui.library

import android.text.format.DateFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.R
import com.anyconsole.shell.library.Consoles
import com.anyconsole.shell.library.Game
import com.anyconsole.shell.library.Importer
import com.anyconsole.shell.ui.appearance.AcTextField
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcDialog
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.components.FocusSurface
import com.anyconsole.shell.ui.theme.AcTheme
import java.util.Date

@Composable
fun GameDetailsDialog(
    game: Game,
    core: CoreInfo?,
    /** There is a point saved on exit: the main button resumes from it. */
    canContinue: Boolean,
    onPlay: () -> Unit,
    onFromStart: () -> Unit,
    onRemove: () -> Unit,
    onDismiss: () -> Unit,
    onFavorite: () -> Unit = {},
    onRename: (String) -> Unit = {},
    onPickCover: () -> Unit = {},
    onFetchCover: () -> Unit = {},
    onClearCover: () -> Unit = {},
    onShortcut: () -> Unit = {},
) {
    val context = LocalContext.current
    var renaming by remember(game.id) { mutableStateOf(false) }
    var name by remember(game.id) { mutableStateOf(game.title) }
    AcDialog(title = (if (game.favorite) "★ " else "") + game.title, onDismiss = onDismiss) {
        if (renaming) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                AcTextField(name, { name = it }, Modifier.weight(1f), placeholder = game.fileName)
                AcButton(stringResource(R.string.action_save), onClick = { onRename(name); renaming = false }, style = AcButtonStyle.Primary)
            }
            Spacer(Modifier.height(12.dp))
        }
        InfoLine(stringResource(R.string.details_file), game.fileName)
        InfoLine(stringResource(R.string.details_console), Consoles.get(game.console).fullName)
        InfoLine(
            stringResource(R.string.details_core),
            core?.let { "${it.label} · ${it.versionName ?: "?"}" } ?: stringResource(R.string.hero_core_missing),
        )
        InfoLine(stringResource(R.string.details_added), DateFormat.getMediumDateFormat(context).format(Date(game.addedAt)))
        Spacer(Modifier.height(20.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            AcButton(
                stringResource(if (canContinue) R.string.action_continue else R.string.action_play),
                onClick = onPlay,
                icon = AcIcons.Play,
                style = AcButtonStyle.Primary,
            )
            if (canContinue) AcButton(stringResource(R.string.action_from_start), onClick = onFromStart)
            AcButton(stringResource(R.string.action_close), onClick = onDismiss)
            Spacer(Modifier.weight(1f))
            AcButton(stringResource(R.string.action_remove), onClick = onRemove, icon = AcIcons.Trash, style = AcButtonStyle.Danger)
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            AcButton(stringResource(if (game.favorite) R.string.action_unfavorite else R.string.action_favorite), onClick = onFavorite)
            AcButton(stringResource(R.string.action_rename), onClick = { name = game.title; renaming = !renaming })
            AcButton(stringResource(R.string.action_shortcut), onClick = onShortcut)
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            AcButton(stringResource(R.string.action_pick_cover), onClick = onPickCover)
            AcButton(stringResource(R.string.action_fetch_cover), onClick = onFetchCover)
            if (game.cover != null) AcButton(stringResource(R.string.action_clear_cover), onClick = onClearCover)
        }
    }
}

@Composable
private fun InfoLine(label: String, value: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
        Text(label, style = AcTheme.type.caption, color = AcTheme.colors.textMuted, modifier = Modifier.width(96.dp))
        Text(value, style = AcTheme.type.body, color = AcTheme.colors.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
fun ChooseCoreDialog(
    fileName: String,
    cores: List<CoreInfo>,
    onChoose: (CoreInfo) -> Unit,
    onDismiss: () -> Unit,
) {
    AcDialog(title = stringResource(R.string.choose_core_title), onDismiss = onDismiss) {
        Text(
            stringResource(R.string.choose_core_body, fileName),
            style = AcTheme.type.body,
            color = AcTheme.colors.textSecondary,
        )
        Spacer(Modifier.height(16.dp))
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            cores.forEach { core ->
                FocusSurface(onClick = { onChoose(core) }, growOnFocus = false, modifier = Modifier.fillMaxWidth()) {
                    CoreRow(core)
                }
            }
        }
    }
}

@Composable
private fun CoreRow(core: CoreInfo) {
    val c = AcTheme.colors
    Row(
        Modifier
            .fillMaxWidth()
            .background(c.surfaceRaised, AcTheme.shapes.medium)
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        ConsoleBadge(Consoles.get(core.console).shortName)
        Column {
            Text(core.label, style = AcTheme.type.label, color = c.text)
            Text(
                stringResource(R.string.core_version, core.versionName ?: "?"),
                style = AcTheme.type.caption,
                color = c.textSecondary,
            )
        }
    }
}

/** Console abbreviation in a square: used in the cores and in the core picker. */
@Composable
fun ConsoleBadge(text: String, size: Int = 44) {
    Box(
        Modifier
            .size(size.dp)
            .background(AcTheme.colors.line, AcTheme.shapes.small),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, style = AcTheme.type.overline, color = AcTheme.colors.text, maxLines = 1)
    }
}

/**
 * "Add": the Android picker chooses files or a folder, never both
 * together, so there is a single button and the choice is made here.
 */
@Composable
fun AddChoiceDialog(onFiles: () -> Unit, onFolder: () -> Unit, onDismiss: () -> Unit) {
    AcDialog(title = stringResource(R.string.add_title), onDismiss = onDismiss) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            AddChoiceRow(AcIcons.Add, stringResource(R.string.add_files), stringResource(R.string.add_files_hint), onFiles)
            AddChoiceRow(AcIcons.Folder, stringResource(R.string.add_folder), stringResource(R.string.add_folder_hint), onFolder)
        }
    }
}

@Composable
private fun AddChoiceRow(icon: ImageVector, title: String, hint: String, onClick: () -> Unit) {
    val c = AcTheme.colors
    FocusSurface(onClick = onClick, growOnFocus = false, modifier = Modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .background(c.surfaceRaised, AcTheme.shapes.medium)
                .padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Icon(icon, contentDescription = null, tint = c.text, modifier = Modifier.size(22.dp))
            Column {
                Text(title, style = AcTheme.type.label, color = c.text)
                Text(hint, style = AcTheme.type.caption, color = c.textSecondary)
            }
        }
    }
}

/** Extraction of a .zip/.7z/.rar in progress. */
@Composable
fun ImportProgressBar(progress: Importer.Progress, modifier: Modifier = Modifier) {
    val c = AcTheme.colors
    val fraction = if (progress.total > 0) (progress.done.toFloat() / progress.total).coerceIn(0f, 1f) else 0f
    Column(
        modifier
            .width(360.dp)
            .background(c.surfaceRaised, AcTheme.shapes.medium)
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) {
        Text(
            stringResource(R.string.import_extracting, progress.name, (fraction * 100).toInt()),
            style = AcTheme.type.caption,
            color = c.text,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(8.dp))
        LinearProgressIndicator(progress = { fraction }, modifier = Modifier.fillMaxWidth(), color = c.accent, trackColor = c.line)
    }
}
