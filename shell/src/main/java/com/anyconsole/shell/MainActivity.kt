package com.anyconsole.shell

import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.anyconsole.shell.ui.AppRoot
import com.anyconsole.shell.ui.theme.AnyConsoleTheme
import com.anyconsole.shell.ui.theme.ThemeStore

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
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
                AppRoot()
            }
        }
    }
}
