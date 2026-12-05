package com.anyconsole.shell

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialTheme(colorScheme = darkColorScheme()) {
                CoreListScreen()
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CoreListScreen() {
    val context = LocalContext.current
    var cores by remember { mutableStateOf(emptyList<CoreInfo>()) }
    // Core escolhido enquanto o seletor de arquivo está aberto.
    var pendingCoreId by rememberSaveable { mutableStateOf<String?>(null) }

    // Cores podem ser instalados/removidos com o app em segundo plano.
    LifecycleResumeEffect(Unit) {
        cores = CoreRegistry.query(context)
        onPauseOrDispose { }
    }

    val pickRom = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val core = cores.firstOrNull { it.id == pendingCoreId }
        pendingCoreId = null
        if (uri != null && core != null) {
            context.startActivity(GameActivity.intent(context, core, uri))
        }
    }

    Scaffold(
        topBar = { TopAppBar(title = { Text(stringResource(R.string.app_name)) }) },
    ) { padding ->
        if (cores.isEmpty()) {
            EmptyState(Modifier.padding(padding))
        } else {
            LazyColumn(contentPadding = padding) {
                items(cores, key = { it.id }) { core ->
                    ListItem(
                        headlineContent = { Text(core.label) },
                        supportingContent = {
                            Text(stringResource(R.string.core_details, core.console, core.versionName ?: "?"))
                        },
                        modifier = Modifier.clickable {
                            pendingCoreId = core.id
                            pickRom.launch(arrayOf("*/*"))
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun EmptyState(modifier: Modifier = Modifier) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(32.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(stringResource(R.string.no_cores_title), style = MaterialTheme.typography.titleLarge)
        Text(
            stringResource(R.string.no_cores_body),
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
    }
}
