package com.anyconsole.shell.ui.cores

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.CoreInfo
import com.anyconsole.shell.R
import com.anyconsole.shell.library.BiosVault
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.theme.AcTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The BIOS files stored in the app ([BiosVault]): which console, how many cores
 * they're in, and which installed consoles still don't run for lack of one.
 */
@Composable
fun BiosCard(cores: List<CoreInfo>) {
    val context = LocalContext.current
    val vault = remember { BiosVault.get(context) }
    val entries by vault.entries.collectAsState()
    val scope = rememberCoroutineScope()
    var status by remember { mutableStateOf<String?>(null) }
    val c = AcTheme.colors
    val strSynced = stringResource(R.string.bios_synced)
    val strNothing = stringResource(R.string.bios_nothing)

    Column(
        Modifier
            .fillMaxWidth()
            .background(c.surface, AcTheme.shapes.medium)
            .border(1.dp, c.line, AcTheme.shapes.medium)
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(stringResource(R.string.bios_title), style = AcTheme.type.heading, color = c.text)
        Text(stringResource(R.string.bios_hint), style = AcTheme.type.caption, color = c.textSecondary)

        val have = entries.flatMap { it.consoles }.toSet()
        val missing = cores.map { it.console }.distinct().filter { it in BiosVault.REQUIRED && it !in have }
        if (missing.isNotEmpty()) {
            Text(
                stringResource(R.string.bios_missing, missing.joinToString(", ") { BiosVault.REQUIRED.getValue(it) }),
                style = AcTheme.type.caption,
                color = c.danger,
            )
        }
        if (entries.isEmpty()) Text(stringResource(R.string.bios_empty), style = AcTheme.type.caption, color = c.textMuted)
        for (e in entries) {
            val targets = cores.count { it.console in e.consoles }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Column(Modifier.weight(1f)) {
                    Text(
                        "${e.console} · ${e.path.substringAfterLast('/')}",
                        style = AcTheme.type.body,
                        color = c.text,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        if (targets == 0) stringResource(R.string.bios_no_core) else stringResource(R.string.bios_cores, targets),
                        style = AcTheme.type.caption,
                        color = c.textMuted,
                    )
                }
                AcButton(stringResource(R.string.action_remove), onClick = { vault.remove(e.path) }, style = AcButtonStyle.Danger)
            }
        }
        if (entries.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            AcButton(
                stringResource(R.string.bios_sync),
                onClick = {
                    scope.launch {
                        val done = withContext(Dispatchers.IO) { vault.sync(cores) }
                        status = if (done.isEmpty()) strNothing else strSynced.format(done.joinToString(" · "))
                    }
                },
            )
        }
        status?.let { Text(it, style = AcTheme.type.caption, color = c.textSecondary) }
    }
}
