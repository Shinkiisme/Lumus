package io.lumus.android

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// The blues of the desktop logo.
private val light = lightColorScheme(
    primary = Color(0xFF205DEA),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE4ECFF),
    onPrimaryContainer = Color(0xFF09278A),
    secondary = Color(0xFF43A4FF),
)
private val dark = darkColorScheme(
    primary = Color(0xFF89B4FF),
    onPrimary = Color(0xFF09278A),
    primaryContainer = Color(0xFF1A3A8F),
    onPrimaryContainer = Color(0xFFE4ECFF),
    secondary = Color(0xFF89E3FF),
)

@Composable
fun LumusTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (isSystemInDarkTheme()) dark else light, content = content)
}
