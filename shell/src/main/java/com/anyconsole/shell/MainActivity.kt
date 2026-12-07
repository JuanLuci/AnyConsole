package com.anyconsole.shell

import android.content.Intent
import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.anyconsole.shell.ui.library.Shortcuts
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.anyconsole.shell.ui.AppRoot
import com.anyconsole.shell.ui.theme.AnyConsoleTheme
import com.anyconsole.shell.ui.theme.ThemeStore

class MainActivity : ComponentActivity() {

    /** Jogo de um atalho da tela inicial, esperando os cores pra abrir. */
    private var launchGame by mutableStateOf<String?>(null)

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.getStringExtra(Shortcuts.EXTRA_GAME)?.let { launchGame = it }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) launchGame = intent.getStringExtra(Shortcuts.EXTRA_GAME)
        enableEdgeToEdge()
        // Tela cheia, como a de jogo: as barras do sistema voltam com um deslize.
        WindowCompat.getInsetsController(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        val themes = ThemeStore.get(this)
        window.setBackgroundDrawable(ColorDrawable(themes.state.value.active.background))
        setContent {
            val theme by themes.state.collectAsState()
            // Fundo da janela na cor da paleta: é o que aparece antes do
            // primeiro quadro e atrás do recorte da câmera.
            LaunchedEffect(theme.active.background) {
                window.setBackgroundDrawable(ColorDrawable(theme.active.background))
            }
            AnyConsoleTheme(theme.active) {
                AppRoot(launchGame) { launchGame = null }
            }
        }
    }
}
