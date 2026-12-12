package com.anyconsole.shell

import android.content.Context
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
import com.anyconsole.shell.settings.AppLanguage
import com.anyconsole.shell.ui.AppRoot
import com.anyconsole.shell.ui.theme.AnyConsoleTheme
import com.anyconsole.shell.ui.theme.ThemeStore

class MainActivity : ComponentActivity() {

    /** Game from a home screen shortcut, waiting for the cores to open. */
    private var launchGame by mutableStateOf<String?>(null)

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(newBase)
        AppLanguage.attach(this, newBase)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.getStringExtra(Shortcuts.EXTRA_GAME)?.let { launchGame = it }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) launchGame = intent.getStringExtra(Shortcuts.EXTRA_GAME)
        enableEdgeToEdge()
        // Full screen, like the game screen: the system bars come back with a swipe.
        WindowCompat.getInsetsController(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
        val themes = ThemeStore.get(this)
        window.setBackgroundDrawable(ColorDrawable(themes.state.value.active.background))
        setContent {
            val theme by themes.state.collectAsState()
            // Window background in the palette color: it's what shows before the
            // first frame and behind the camera cutout.
            LaunchedEffect(theme.active.background) {
                window.setBackgroundDrawable(ColorDrawable(theme.active.background))
            }
            AnyConsoleTheme(theme.active) {
                AppRoot(launchGame) { launchGame = null }
            }
        }
    }
}
