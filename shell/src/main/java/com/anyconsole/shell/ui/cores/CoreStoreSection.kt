package com.anyconsole.shell.ui.cores

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.R
import com.anyconsole.shell.errors.text
import com.anyconsole.shell.library.Consoles
import com.anyconsole.shell.store.CoreCatalog
import com.anyconsole.shell.store.CoreWarning
import com.anyconsole.shell.store.CoreWarnings
import com.anyconsole.shell.store.StoreState
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.library.ConsoleBadge
import com.anyconsole.shell.ui.theme.AcTheme

/**
 * "Download cores" (GitHub build): the release's catalog, with install,
 * update and remove. The downloaded core runs inside the app, no extra APK.
 */
fun LazyGridScope.coreStoreItems(store: StoreState) {
    item(span = { GridItemSpan(maxLineSpan) }) {
        val c = AcTheme.colors
        Column(Modifier.padding(top = 12.dp, bottom = 4.dp)) {
            Text(stringResource(R.string.store_title), style = AcTheme.type.title, color = c.text)
            Spacer(Modifier.height(4.dp))
            Text(stringResource(R.string.store_subtitle), style = AcTheme.type.body, color = c.textSecondary)
        }
    }
    when (val cat = store.catalog) {
        StoreState.Catalog.Loading -> item(span = { GridItemSpan(maxLineSpan) }) {
            Text(stringResource(R.string.store_loading), style = AcTheme.type.body, color = AcTheme.colors.textMuted)
        }
        is StoreState.Catalog.Failed -> item(span = { GridItemSpan(maxLineSpan) }) {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(cat.failure.text(LocalContext.current, R.string.store_failed), style = AcTheme.type.body, color = AcTheme.colors.danger)
                AcButton(stringResource(R.string.store_retry), onClick = { store.refresh() })
            }
        }
        StoreState.Catalog.Unpublished -> item(span = { GridItemSpan(maxLineSpan) }) {
            Text(stringResource(R.string.store_unpublished), style = AcTheme.type.body, color = AcTheme.colors.textMuted)
        }
        is StoreState.Catalog.Ready -> items(cat.catalog.cores, key = { "store/" + it.id }) { StoreCard(it, store) }
    }
}

@Composable
private fun StoreCard(e: CoreCatalog.Entry, store: StoreState) {
    val c = AcTheme.colors
    val status = store.status(e)
    Column(
        Modifier
            .fillMaxWidth()
            .background(c.surface, AcTheme.shapes.medium)
            .border(1.dp, c.line, AcTheme.shapes.medium)
            .padding(18.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            ConsoleBadge(Consoles.get(e.consoles.firstOrNull().orEmpty()).shortName, size = 52)
            Column(Modifier.weight(1f)) {
                Text(e.name, style = AcTheme.type.heading, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    e.consoles.joinToString(" · ") { Consoles.get(it).fullName },
                    style = AcTheme.type.caption,
                    color = c.textSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        CoreWarnings.of(e.id)?.let { WarningNote(it) }
        Spacer(Modifier.height(10.dp))
        Text(
            listOfNotNull(
                if (e.size > 0) stringResource(R.string.store_size, e.size / 1_048_576f) else null,
                e.license.takeIf { it.isNotEmpty() },
            ).joinToString(" · "),
            style = AcTheme.type.caption,
            color = c.textMuted,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(14.dp))
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            when (status) {
                StoreState.Status.Available ->
                    AcButton(stringResource(R.string.store_install), onClick = { store.install(e) }, style = AcButtonStyle.Primary)
                StoreState.Status.Update -> {
                    AcButton(stringResource(R.string.store_update), onClick = { store.install(e) }, style = AcButtonStyle.Primary)
                    AcButton(stringResource(R.string.store_remove), onClick = { store.remove(e.id) }, style = AcButtonStyle.Danger)
                }
                StoreState.Status.Installed -> {
                    Text(stringResource(R.string.store_installed), style = AcTheme.type.label, color = c.success)
                    Box(Modifier.weight(1f))
                    AcButton(stringResource(R.string.store_remove), onClick = { store.remove(e.id) }, style = AcButtonStyle.Danger)
                }
                is StoreState.Status.Downloading -> Text(
                    status.fraction?.let { stringResource(R.string.store_downloading_pct, (it * 100).toInt()) }
                        ?: stringResource(R.string.store_downloading),
                    style = AcTheme.type.label,
                    color = c.textSecondary,
                )
                is StoreState.Status.Failed -> Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(status.failure.text(LocalContext.current, R.string.store_install_failed), style = AcTheme.type.caption, color = c.danger, maxLines = 4, overflow = TextOverflow.Ellipsis)
                    AcButton(stringResource(R.string.store_retry), onClick = { store.install(e) })
                }
            }
        }
    }
}

/** Label and one line that explains it, read together by screen readers. */
@Composable
private fun WarningNote(w: CoreWarning) {
    val c = AcTheme.colors
    val color = c.warning(w)
    val (label, body) = when (w) {
        CoreWarning.EXPERIMENTAL -> R.string.store_warning_experimental to R.string.store_warning_experimental_body
        CoreWarning.HEAVY -> R.string.store_warning_heavy to R.string.store_warning_heavy_body
    }
    Column(
        Modifier
            .padding(top = 12.dp)
            .semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(
            stringResource(label),
            style = AcTheme.type.label,
            color = color,
            modifier = Modifier
                .border(1.dp, color, AcTheme.shapes.small)
                .padding(horizontal = 8.dp, vertical = 2.dp),
        )
        Text(stringResource(body), style = AcTheme.type.caption, color = c.textSecondary)
    }
}
