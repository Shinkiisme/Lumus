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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

data class PillColors(val fill: Color, val ink: Color)

data class LumusTokens(
    val dark: Boolean,
    val canvas: Color,
    val surface: Color,
    val well: Color,
    val hairline: Color,
    val divider: Color,
    val ink: Color,
    val secondary: Color,
    val tertiary: Color,
    // The ring of an unticked item: quiet, yet 3:1 against the page.
    val rule: Color,
    val cobalt: Color,
    val container: Color,
    val wash: Color,
    val deadline: Color,
    val personal: Color,
    val active: PillColors,
    val submitted: PillColors,
    val pending: PillColors,
    val urgent: PillColors,
)

private val porcelain = LumusTokens(
    dark = false,
    canvas = Color.White, surface = Color.White, well = Color(0xFFF0F1F4),
    hairline = Color(0xFFE1E4E9), divider = Color(0xFFE1E4E9),
    ink = Color(0xFF161719), secondary = Color(0xFF4B505B), tertiary = Color(0xFF686E7A), rule = Color(0xFF8E939D),
    cobalt = Color(0xFF1D5FBF), container = Color(0xFFEAF1FC), wash = Color(0xFFEAF1FC),
    deadline = Color(0xFFA8480A), personal = Color(0xFF04765F),
    active = PillColors(Color(0xFFE8F1FF), Color(0xFF1D5FBF)),
    submitted = PillColors(Color(0xFFDFF3EC), Color(0xFF0A6A56)),
    pending = PillColors(Color(0xFFFDF0D5), Color(0xFF9A4D09)),
    urgent = PillColors(Color(0xFFFDECEC), Color(0xFFB42328)),
)

private val midnight = LumusTokens(
    dark = true,
    canvas = Color(0xFF141519), surface = Color(0xFF1D1F25), well = Color(0xFF262932),
    hairline = Color(0xFF2C2F38), divider = Color(0xFF2C2F38),
    ink = Color(0xFFF3F4F8), secondary = Color(0xFFB9BDC9), tertiary = Color(0xFF7A8090), rule = Color(0xFF767A88),
    cobalt = Color(0xFFA7CCFF), container = Color(0xFF222C3D), wash = Color(0xFF222C3D),
    deadline = Color(0xFFF5B27A), personal = Color(0xFF69DBBB),
    active = PillColors(Color(0xFF22324B), Color(0xFFA7CCFF)),
    submitted = PillColors(Color(0xFF1D3831), Color(0xFF69DBBB)),
    pending = PillColors(Color(0xFF3D3018), Color(0xFFFFBD78)),
    urgent = PillColors(Color(0xFF422125), Color(0xFFFF9C96)),
)

internal val SUBJECT_LIGHT = arrayOf(
    Color(0xFF1D5FBF), Color(0xFF0D8A6A), Color(0xFF7048C6), Color(0xFFB86B00), Color(0xFF0284A8),
    Color(0xFFB03A7E), Color(0xFF4F8419), Color(0xFF3F51B5), Color(0xFFB4532A), Color(0xFF3B7A8C),
)
internal val SUBJECT_DARK = arrayOf(
    Color(0xFF7EB4FF), Color(0xFF5AD6B2), Color(0xFFB69BFF), Color(0xFFF2B65E), Color(0xFF5CCBE8),
    Color(0xFFEA8FC4), Color(0xFF9ED16B), Color(0xFF92A0F8), Color(0xFFE89C78), Color(0xFF83BFD0),
)

private fun LumusTokens.scheme() = (if (dark) darkColorScheme() else lightColorScheme()).copy(
    primary = cobalt, onPrimary = if (dark) Color(0xFF0C2242) else surface,
    primaryContainer = container, onPrimaryContainer = cobalt,
    inversePrimary = if (dark) porcelain.cobalt else midnight.cobalt,
    secondary = cobalt, onSecondary = if (dark) canvas else surface,
    secondaryContainer = well, onSecondaryContainer = ink,
    tertiary = personal, onTertiary = if (dark) canvas else surface,
    tertiaryContainer = submitted.fill, onTertiaryContainer = submitted.ink,
    background = canvas, onBackground = ink,
    surface = surface, onSurface = ink, surfaceTint = surface,
    surfaceVariant = well, onSurfaceVariant = secondary,
    inverseSurface = ink, inverseOnSurface = canvas,
    error = urgent.ink, onError = if (dark) canvas else surface,
    errorContainer = urgent.fill, onErrorContainer = urgent.ink,
    outline = tertiary, outlineVariant = hairline,
    surfaceBright = surface, surfaceDim = canvas, surfaceContainerLowest = canvas,
    surfaceContainerLow = surface, surfaceContainer = surface,
    surfaceContainerHigh = well, surfaceContainerHighest = well,
)

private val light = porcelain.scheme()
private val dark = midnight.scheme()
private val LocalLumus = staticCompositionLocalOf { porcelain }
val lumus: LumusTokens
    @Composable @ReadOnlyComposable get() = LocalLumus.current
val nextColor: Color
    @Composable @ReadOnlyComposable get() = lumus.wash

private val Geist = FontFamily(
    Font(R.font.geist_regular, FontWeight.Normal),
    Font(R.font.geist_semibold, FontWeight.SemiBold),
)

private fun style(size: Int, line: Int, bold: Boolean = false) = TextStyle(
    fontFamily = Geist,
    fontWeight = if (bold) FontWeight.SemiBold else FontWeight.Normal,
    fontSize = size.sp,
    lineHeight = line.sp,
    letterSpacing = if (size >= 24) (-0.4).sp else 0.sp,
    fontFeatureSettings = "tnum",
)

// Geist ships 400 and 600 only, so every style names one of the two.
private val type = Typography(
    displayLarge = style(52, 58, true),
    displayMedium = style(44, 50, true),
    displaySmall = style(36, 44, true),
    headlineLarge = style(30, 38, true),
    headlineMedium = style(26, 34, true),
    headlineSmall = style(25, 32, true),
    titleLarge = style(20, 28, true),
    titleMedium = style(17, 23, true),
    titleSmall = style(14, 20, true),
    bodyLarge = style(16, 24),
    bodyMedium = style(15, 21),
    bodySmall = style(13, 18),
    labelLarge = style(14, 20, true),
    labelMedium = style(12, 16, true),
    labelSmall = style(11, 16, true),
)

private val shapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(18.dp),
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

enum class TextScale(val label: String, val detail: String, val factor: Float) {
    Small("Nhỏ", "90%", 0.90f),
    Normal("Mặc định", "100%", 1.00f),
    Large("Lớn", "110%", 1.10f),
    ExtraLarge("Rất lớn", "125%", 1.25f);

    companion object {
        fun parse(name: String?): TextScale =
            entries.firstOrNull { it.name.equals(name?.trim(), ignoreCase = true) } ?: Normal
    }
}

fun scaledFontScale(systemFontScale: Float, scale: TextScale): Float =
    (systemFontScale * scale.factor).coerceIn(0.75f, 2.5f)

@Composable
fun LumusTheme(night: Boolean, textScale: TextScale = TextScale.Normal, content: @Composable () -> Unit) {
    val density = LocalDensity.current
    CompositionLocalProvider(
        LocalLumus provides if (night) midnight else porcelain,
        LocalReducedMotion provides rememberReducedMotion(),
        LocalDensity provides Density(density.density, scaledFontScale(density.fontScale, textScale)),
    ) {
        MaterialTheme(colorScheme = if (night) dark else light, typography = type, shapes = shapes, content = content)
    }
}
