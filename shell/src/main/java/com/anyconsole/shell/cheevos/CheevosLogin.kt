package com.anyconsole.shell.cheevos

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.anyconsole.shell.R
import com.anyconsole.shell.ui.appearance.AcTextField
import com.anyconsole.shell.ui.components.AcButton
import com.anyconsole.shell.ui.components.AcButtonStyle
import com.anyconsole.shell.ui.components.AcDialog
import com.anyconsole.shell.ui.theme.AcTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Signing in to RetroAchievements: the user types their account, the app exchanges it
 * for a token and stores only the token. [onDone] receives the username (null: cancelled).
 */
@Composable
fun CheevosLogin(onDone: (String?) -> Unit, onMessage: (String) -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var user by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val failed = stringResource(R.string.cheevos_login_failed)
    val welcome = stringResource(R.string.cheevos_logged_as)
    AcDialog(stringResource(R.string.cheevos_login_title), onDismiss = { if (!busy) onDone(null) }) {
        Text(stringResource(R.string.cheevos_login_hint), style = AcTheme.type.label, color = AcTheme.colors.textSecondary)
        Spacer(Modifier.height(12.dp))
        AcTextField(
            user,
            { user = it.trim() },
            Modifier.fillMaxWidth(),
            placeholder = stringResource(R.string.cheevos_user),
            capitalization = KeyboardCapitalization.None,
        )
        Spacer(Modifier.height(8.dp))
        AcTextField(password, { password = it }, Modifier.fillMaxWidth(), placeholder = stringResource(R.string.cheevos_password), password = true)
        error?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = AcTheme.type.label, color = AcTheme.colors.danger)
        }
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            AcButton(
                stringResource(R.string.cheevos_login),
                style = AcButtonStyle.Primary,
                enabled = !busy && user.isNotEmpty() && password.isNotEmpty(),
                onClick = {
                    busy = true
                    error = null
                    scope.launch {
                        val result = withContext(Dispatchers.IO) { Cheevos.login(user, password) }
                        busy = false
                        when (result) {
                            is Cheevos.Login.Ok -> {
                                val name = result.user.ifEmpty { user }
                                Cheevos.Account(context).save(name, result.token)
                                password = ""
                                onMessage(welcome.format(name))
                                onDone(name)
                            }
                            is Cheevos.Login.Failed -> error = result.message ?: failed
                        }
                    }
                },
            )
            AcButton(stringResource(R.string.cheevos_cancel), enabled = !busy, onClick = { onDone(null) })
        }
    }
}
