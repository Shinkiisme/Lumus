package io.lumus.android

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// The desktop's palette (apps/desktop/src/ui.rs, Colors) mapped onto Material roles:
// paper is the surface, sky and hover the container steps, line and rule the outlines, one blue.
private val light = lightColorScheme(
    primary = Color(0xFF1D5FBF),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFEAF3FF),
    onPrimaryContainer = Color(0xFF1D5FBF),
    inversePrimary = Color(0xFFA7CCFF),
    secondary = Color(0xFF1D5FBF),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFEFF0F2),
    onSecondaryContainer = Color(0xFF161719),
    tertiary = Color(0xFF1D5FBF),
    onTertiary = Color.White,
    background = Color.White,
    onBackground = Color(0xFF161719),
    surface = Color.White,
    onSurface = Color(0xFF161719),
    surfaceVariant = Color(0xFFF7F8F9),
    onSurfaceVariant = Color(0xFF64676E),
    surfaceTint = Color.White,
    inverseSurface = Color(0xFF161719),
    inverseOnSurface = Color.White,
    error = Color(0xFFB42328),
    onError = Color.White,
    errorContainer = Color(0xFFFCEBEC),
    onErrorContainer = Color(0xFFB42328),
    outline = Color(0xFFC9CBD0),
    outlineVariant = Color(0xFFE6E7EA),
    surfaceBright = Color.White,
    surfaceDim = Color(0xFFEFF0F2),
    surfaceContainerLowest = Color.White,
    surfaceContainerLow = Color(0xFFF7F8F9),
    surfaceContainer = Color(0xFFF7F8F9),
    surfaceContainerHigh = Color(0xFFEFF0F2),
    surfaceContainerHighest = Color(0xFFEFF0F2),
)
private val dark = darkColorScheme(
    primary = Color(0xFFA7CCFF),
    onPrimary = Color(0xFF141519),
    primaryContainer = Color(0xFF2C3A50),
    onPrimaryContainer = Color(0xFFA7CCFF),
    inversePrimary = Color(0xFF1D5FBF),
    secondary = Color(0xFFA7CCFF),
    onSecondary = Color(0xFF141519),
    secondaryContainer = Color(0xFF30333C),
    onSecondaryContainer = Color(0xFFF3F4F8),
    tertiary = Color(0xFFA7CCFF),
    onTertiary = Color(0xFF141519),
    background = Color(0xFF141519),
    onBackground = Color(0xFFF3F4F8),
    surface = Color(0xFF141519),
    onSurface = Color(0xFFF3F4F8),
    surfaceVariant = Color(0xFF22242B),
    onSurfaceVariant = Color(0xFFB9BDC9),
    surfaceTint = Color(0xFF141519),
    inverseSurface = Color(0xFFF3F4F8),
    inverseOnSurface = Color(0xFF141519),
    error = Color(0xFFFF9999),
    onError = Color(0xFF141519),
    errorContainer = Color(0xFF4A2326),
    onErrorContainer = Color(0xFFFF9999),
    outline = Color(0xFF767A88),
    outlineVariant = Color(0xFF30333C),
    surfaceBright = Color(0xFF22242B),
    surfaceDim = Color(0xFF141519),
    surfaceContainerLowest = Color(0xFF141519),
    surfaceContainerLow = Color(0xFF18191E),
    surfaceContainer = Color(0xFF22242B),
    surfaceContainerHigh = Color(0xFF30333C),
    surfaceContainerHighest = Color(0xFF30333C),
)

// The desktop's "next" colour, behind the item that comes up next; Material has no role for it.
private val LocalNext = staticCompositionLocalOf { Color(0xFFEAF3FF) }
val nextColor: Color
    @Composable @ReadOnlyComposable get() = LocalNext.current

private val Geist = FontFamily(
    Font(R.font.geist_regular, FontWeight.Normal),
    Font(R.font.geist_semibold, FontWeight.SemiBold),
)

private fun style(size: Int, line: Int, bold: Boolean = false) = TextStyle(
    fontFamily = Geist,
    fontWeight = if (bold) FontWeight.SemiBold else FontWeight.Normal,
    fontSize = size.sp,
    lineHeight = line.sp,
    letterSpacing = 0.sp,
)

// Geist ships 400 and 600 only, so every style names one of the two.
private val type = Typography(
    displaySmall = style(36, 44, true),
    headlineLarge = style(30, 38, true),
    headlineMedium = style(26, 34, true),
    headlineSmall = style(24, 32, true),
    titleLarge = style(20, 28, true),
    titleMedium = style(16, 24, true),
    titleSmall = style(14, 20, true),
    bodyLarge = style(16, 24),
    bodyMedium = style(14, 20),
    bodySmall = style(12, 16),
    labelLarge = style(14, 20, true),
    labelMedium = style(12, 16, true),
    labelSmall = style(11, 16, true),
)

private val shapes = Shapes(
    extraSmall = RoundedCornerShape(10.dp),
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(16.dp),
    extraLarge = RoundedCornerShape(24.dp),
)

enum class ThemeMode(val label: String) {
    System("Theo hệ thống"), Light("Sáng"), Dark("Tối");

    fun isDark(systemDark: Boolean) = when (this) {
        System -> systemDark
        Light -> false
        Dark -> true
    }
}

@Composable
fun LumusTheme(night: Boolean, content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalNext provides if (night) Color(0xFF262B36) else Color(0xFFEAF3FF)) {
        MaterialTheme(colorScheme = if (night) dark else light, typography = type, shapes = shapes, content = content)
    }
}
