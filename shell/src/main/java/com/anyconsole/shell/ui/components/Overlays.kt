package com.anyconsole.shell.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.anyconsole.shell.ui.theme.AcTheme
import kotlinx.coroutines.delay

/** Dialog with AnyConsole's look (the Material one looks like Material). */
@Composable
fun AcDialog(
    title: String,
    onDismiss: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Column(
            Modifier
                .widthIn(min = 360.dp, max = 520.dp)
                .background(AcTheme.colors.surface, AcTheme.shapes.large)
                .border(1.dp, AcTheme.colors.line, AcTheme.shapes.large)
                .padding(24.dp),
        ) {
            Text(title, style = AcTheme.type.title, color = AcTheme.colors.text)
            Spacer(Modifier.height(16.dp))
            content()
        }
    }
}

@Stable
class ToastState {
    var message by mutableStateOf<String?>(null)
        private set
    private var serial by mutableStateOf(0)

    fun show(text: String) {
        message = text
        serial++
    }

    @Composable
    internal fun AutoDismiss() {
        LaunchedEffect(serial) {
            if (message != null) {
                delay(3500)
                message = null
            }
        }
    }
}

@Composable
fun rememberToastState() = remember { ToastState() }

/** Short notice that slides up from the bottom, centered, and goes away on its own. */
@Composable
fun AcToast(state: ToastState, modifier: Modifier = Modifier) {
    state.AutoDismiss()
    var last by remember { mutableStateOf("") }
    state.message?.let { last = it }
    AnimatedVisibility(
        visible = state.message != null,
        modifier = modifier,
        enter = fadeIn() + slideInVertically { it / 2 },
        exit = fadeOut() + slideOutVertically { it / 2 },
    ) {
        Text(
            last,
            style = AcTheme.type.body,
            color = AcTheme.colors.text,
            modifier = Modifier
                .widthIn(max = 520.dp)
                .background(AcTheme.colors.surfaceRaised, AcTheme.shapes.medium)
                .border(1.dp, AcTheme.colors.line, AcTheme.shapes.medium)
                .padding(horizontal = 18.dp, vertical = 12.dp),
        )
    }
}
