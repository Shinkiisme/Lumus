package io.lumus.android

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LocalRippleConfiguration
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
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

data class LumusTokens(
    val dark: Boolean,
    val sheet: Color,
    val soft: Color,
    // The open item inside a pill.
    val nang: Color,
    val line: Color,
    val ink: Color,
    val ink2: Color,
    // Decoration only, never text that has to be read.
    val ink3: Color,
    val blue: Color,
    val onBlue: Color,
    val blues: Color,
    val warn: Color,
    // Worth a look, but nothing is wrong.
    val amber: Color,
)

private val porcelain = LumusTokens(
    dark = false,
    sheet = Color.White, soft = Color(0xFFF1F3F7), nang = Color.White, line = Color(0xFFE8EBF0),
    ink = Color(0xFF121926), ink2 = Color(0xFF5A6372), ink3 = Color(0xFF8C95A3),
    blue = Color(0xFF164FDA), onBlue = Color.White, blues = Color(0xFFE9EFFF), warn = Color(0xFFB42328), amber = Color(0xFF8A5200),
)

private val midnight = LumusTokens(
    dark = true,
    sheet = Color(0xFF0F1218), soft = Color(0xFF1C212B), nang = Color(0xFF2B3240), line = Color(0xFF262C38),
    ink = Color(0xFFF0F3F8), ink2 = Color(0xFFA7B0BF), ink3 = Color(0xFF7A8392),
    blue = Color(0xFF9DB8FF), onBlue = Color(0xFF0B1838), blues = Color(0xFF1D2948), warn = Color(0xFFFF9D92), amber = Color(0xFFF0C070),
)

/** The ten course colours, as paper and ink, in palette order. */
internal val SUBJECT_DARK = arrayOf(
    Color(0xFFCFEEE0), Color(0xFFD3E6FB), Color(0xFFFBE3B4), Color(0xFFFBD8C4), Color(0xFFE2DAFA),
    Color(0xFFDCEFC4), Color(0xFFFAD5E2), Color(0xFFC9ECF2), Color(0xFFEFCFF3), Color(0xFFE6D8BF),
)
internal val SUBJECT_LIGHT = arrayOf(
    Color(0xFF0A4535), Color(0xFF0C3A70), Color(0xFF5E3B00), Color(0xFF6F2A0C), Color(0xFF3B2580),
    Color(0xFF2F4D0C), Color(0xFF6D1440), Color(0xFF07454F), Color(0xFF5A1A66), Color(0xFF4D350F),
)

private fun LumusTokens.scheme() = (if (dark) darkColorScheme() else lightColorScheme()).copy(
    primary = blue, onPrimary = onBlue,
    primaryContainer = blues, onPrimaryContainer = blue,
    inversePrimary = if (dark) porcelain.blue else midnight.blue,
    secondary = blue, onSecondary = onBlue,
    secondaryContainer = soft, onSecondaryContainer = ink,
    tertiary = ink2, onTertiary = sheet,
    tertiaryContainer = soft, onTertiaryContainer = ink2,
    background = sheet, onBackground = ink,
    surface = sheet, onSurface = ink, surfaceTint = sheet,
    surfaceVariant = soft, onSurfaceVariant = ink2,
    inverseSurface = ink, inverseOnSurface = sheet,
    error = warn, onError = sheet, errorContainer = warn.copy(alpha = .10f), onErrorContainer = warn,
    outline = ink2, outlineVariant = line,
    surfaceBright = sheet, surfaceDim = sheet, surfaceContainerLowest = sheet,
    surfaceContainerLow = sheet, surfaceContainer = sheet,
    surfaceContainerHigh = soft, surfaceContainerHighest = soft,
)

private val light = porcelain.scheme()
private val dark = midnight.scheme()
private val LocalLumus = staticCompositionLocalOf { porcelain }
val lumus: LumusTokens
    @Composable @ReadOnlyComposable get() = LocalLumus.current

private val BeVietnam = FontFamily(
    Font(R.font.be_vietnam_pro_regular, FontWeight.Normal),
    Font(R.font.be_vietnam_pro_medium, FontWeight.Medium),
    Font(R.font.be_vietnam_pro_semibold, FontWeight.SemiBold),
)

/** A text style as the design writes it: size, line height as a factor, letter spacing in em. */
internal fun lumusStyle(size: Float, line: Float, tracking: Float, weight: FontWeight = FontWeight.Normal) = TextStyle(
    fontFamily = BeVietnam,
    fontWeight = weight,
    fontSize = size.sp,
    lineHeight = (size * line).sp,
    letterSpacing = tracking.em,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
    platformStyle = PlatformTextStyle(includeFontPadding = false),
    fontFeatureSettings = "tnum",
)

private val Bold = FontWeight.SemiBold
private val type = Typography(
    displayLarge = lumusStyle(52f, 1.15f, -0.03f, Bold),
    displayMedium = lumusStyle(44f, 1.15f, -0.03f, Bold),
    displaySmall = lumusStyle(36f, 1.2f, -0.03f, Bold),
    headlineLarge = lumusStyle(30f, 1.45f, -0.03f, Bold),
    headlineMedium = lumusStyle(26f, 1.3f, -0.03f, Bold),
    headlineSmall = lumusStyle(25f, 1.24f, -0.03f, Bold),
    titleLarge = lumusStyle(20f, 1.35f, -0.024f, Bold),
    titleMedium = lumusStyle(17f, 1.35f, -0.02f, Bold),
    titleSmall = lumusStyle(14f, 1.45f, -0.012f, Bold),
    bodyLarge = lumusStyle(16f, 1.45f, -0.01f),
    bodyMedium = lumusStyle(15f, 1.45f, -0.006f),
    bodySmall = lumusStyle(13f, 1.45f, -0.006f),
    labelLarge = lumusStyle(14.5f, 1.4f, -0.012f, Bold),
    labelMedium = lumusStyle(12f, 1.35f, -0.01f, Bold),
    labelSmall = lumusStyle(11f, 1.45f, -0.006f, Bold),
)

/** The design widens the spaces of its semibold lines by [extra] em. */
internal fun wide(text: String, tracking: Float, extra: Float = 0.05f): AnnotatedString = buildAnnotatedString {
    append(text)
    text.forEachIndexed { i, c -> if (c == ' ') addStyle(SpanStyle(letterSpacing = (tracking + extra).em), i, i + 1) }
}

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

private val touch = Pencil()

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LumusTheme(night: Boolean, textScale: TextScale = TextScale.Normal, content: @Composable () -> Unit) {
    val density = LocalDensity.current
    CompositionLocalProvider(
        LocalLumus provides if (night) midnight else porcelain,
        LocalReducedMotion provides rememberReducedMotion(),
        LocalDensity provides Density(density.density, scaledFontScale(density.fontScale, textScale)),
    ) {
        MaterialTheme(colorScheme = if (night) dark else light, typography = type, shapes = shapes) {
            CompositionLocalProvider(LocalIndication provides touch, LocalRippleConfiguration provides null, content = content)
        }
    }
}
