package com.anyconsole.shell.ui.cores

import android.content.Intent
import android.net.Uri
import android.provider.Settings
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.R
import com.anyconsole.shell.library.Consoles
import com.anyconsole.shell.library.CoreMatch
import com.anyconsole.shell.store.CoreStore
import com.anyconsole.shell.store.StoreState
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcIcons
import com.anyconsole.shell.ui.empty.NoCoresState
import com.anyconsole.shell.ui.library.ConsoleBadge
import com.anyconsole.shell.ui.theme.AcTheme

@Composable
fun CoresScreen(cores: List<CoreInfo>, onRescan: () -> Unit, modifier: Modifier = Modifier) {
    // GitHub build: core store on the same screen (see CoreStoreSection).
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val store = remember { if (CoreStore.enabled) StoreState(context, scope, onRescan) else null }
    LaunchedEffect(store) { store?.refresh() }
    if (cores.isEmpty() && store == null) {
        NoCoresState(onRescan = onRescan, modifier = modifier)
        return
    }
    val c = AcTheme.colors
    LazyVerticalGrid(
        columns = GridCells.Adaptive(minSize = 340.dp),
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 24.dp, end = 24.dp, top = 28.dp, bottom = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            Column(Modifier.padding(bottom = 4.dp)) {
                Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(stringResource(R.string.cores_title), style = AcTheme.type.title, color = c.text)
                    Text(
                        pluralStringResource(R.plurals.cores_installed, cores.size, cores.size),
                        style = AcTheme.type.caption,
                        color = c.textMuted,
                        modifier = Modifier.padding(bottom = 4.dp),
                    )
                }
                Spacer(Modifier.height(4.dp))
                Text(
                    stringResource(R.string.cores_subtitle),
                    style = AcTheme.type.body,
                    color = c.textSecondary,
                    modifier = Modifier.widthIn(max = 560.dp),
                )
            }
        }
        items(cores, key = { it.id }) { CoreCard(it, onRemove = { id -> store?.remove(id) }) }
        if (store != null) coreStoreItems(store)
        item(span = { GridItemSpan(maxLineSpan) }) { BiosCard(cores) }
        item(span = { GridItemSpan(maxLineSpan) }) { AboutCores() }
    }
}

@Composable
private fun CoreCard(core: CoreInfo, onRemove: (String) -> Unit) {
    val c = AcTheme.colors
    val context = LocalContext.current
    Column(
        Modifier
            .fillMaxWidth()
            .background(c.surface, AcTheme.shapes.medium)
            .border(1.dp, c.line, AcTheme.shapes.medium)
            .padding(18.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            ConsoleBadge(Consoles.get(core.console).shortName, size = 52)
            Column(Modifier.weight(1f)) {
                Text(core.label, style = AcTheme.type.heading, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    "${Consoles.get(core.console).fullName} · ${stringResource(R.string.core_version, core.versionName ?: "?")}",
                    style = AcTheme.type.caption,
                    color = c.textSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Box(Modifier.size(7.dp).background(c.success, CircleShape))
                Text(
                    stringResource(R.string.core_ready),
                    style = AcTheme.type.caption,
                    color = c.textSecondary,
                )
            }
        }
        Spacer(Modifier.height(14.dp))
        Text(
            extensionsLabel(CoreMatch.shownExtensions(core)),
            style = AcTheme.type.caption,
            color = c.textMuted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (core.runtimeId == null) {
            Text(core.packageName, style = AcTheme.type.caption, color = c.textMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Spacer(Modifier.height(14.dp))
        if (core.runtimeId != null) {
            // Downloaded core: runs inside the app, has no app screen to open.
            AcButton(stringResource(R.string.store_remove), onClick = { onRemove(core.runtimeId) }, style = AcButtonStyle.Danger)
        } else {
            AcButton(
                stringResource(R.string.action_app_info),
                icon = AcIcons.OpenExternal,
                onClick = {
                    context.startActivity(
                        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", core.packageName, null)),
                    )
                },
            )
        }
    }
}

@Composable
private fun extensionsLabel(extensions: List<String>): String =
    if (extensions.isEmpty() || "*" in extensions) {
        stringResource(R.string.core_any_extension)
    } else {
        extensions.joinToString("  ") { ".$it" }
    }

@Composable
private fun AboutCores() {
    val c = AcTheme.colors
    Row(
        Modifier
            .fillMaxWidth()
            .border(1.dp, c.line, AcTheme.shapes.medium)
            .padding(18.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        androidx.compose.material3.Icon(AcIcons.Cores, contentDescription = null, tint = c.textMuted, modifier = Modifier.size(22.dp))
        Column {
            Text(stringResource(R.string.cores_about_title), style = AcTheme.type.label, color = c.text)
            Spacer(Modifier.height(4.dp))
            Text(stringResource(R.string.cores_about_body), style = AcTheme.type.body, color = c.textSecondary)
        }
    }
}
