package io.lumus.android

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.core.view.WindowCompat

class MainActivity : ComponentActivity() {
    private val model: LumusModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // A recreated activity already handled the notification that started it.
        if (savedInstanceState == null) handle(intent)
        val launchedFromLink = intent?.getStringExtra(EXTRA_LINK) != null || intent?.action in shortcuts
        setContent {
            val app = application as LumusApp
            val dark = app.themeMode.isDark(isSystemInDarkTheme())
            LaunchedEffect(dark) {
                val bars = WindowCompat.getInsetsController(window, window.decorView)
                bars.isAppearanceLightStatusBars = !dark
                bars.isAppearanceLightNavigationBars = !dark
            }
            LumusTheme(dark, textScale = app.textScale) { LumusScreen(model, launchedFromLink = launchedFromLink, onClose = ::finish) }
        }
    }

    override fun onResume() {
        super.onResume()
        (application as LumusApp).updates.onAppResume(this)
        model.resume()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handle(intent)
    }

    private fun handle(intent: Intent) {
        if (intent.action == Intent.ACTION_SEND) {
            val input = when (intent.type) {
                "text/plain" -> intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.take(16000)
                    ?.let { Screen.Assistant(initial = it.toString()) }
                "image/jpeg", "image/png" -> androidx.core.content.IntentCompat.getParcelableExtra(
                    intent, Intent.EXTRA_STREAM, android.net.Uri::class.java
                )?.takeIf { it.scheme == "content" && it.authority != "$packageName.files" }
                    ?.let { Screen.Assistant(image = it) }
                else -> null
            }
            if (input != null) model.receiveShare(input)
            return
        }
        intent.action?.takeIf { it in shortcuts }?.let { model.shortcut(it) }
        if (applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0) {
            intent.getStringExtra(EXTRA_CAPTURE)?.let { model.prepareCapture(it) }
        }
        intent.getStringExtra(EXTRA_LINK)?.let(model::open)
    }

    companion object {
        const val EXTRA_LINK = "io.lumus.android.LINK"
        private const val EXTRA_CAPTURE = "capture"
        // Also written in res/xml/shortcuts.xml.
        const val ACTION_ASK = "io.lumus.android.ASK"
        const val ACTION_SAY = "io.lumus.android.SAY"
        private val shortcuts = listOf(ACTION_ASK, ACTION_SAY)
    }
}
