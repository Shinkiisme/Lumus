package io.lumus.android

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.sqrt

/** A lesson block: pale paper in the subject's colour, pencil-shaded, with its name in a deep shade. */
data class LessonColors(val fill: Color, val line: Color, val name: Color)

/** [accent] mixed into [other], as CSS color-mix does in sRGB. */
private fun mix(accent: Color, share: Float, other: Color) = accent.copy(alpha = share).compositeOver(other)

/** [accent] is the subject's light-theme colour in both themes. */
fun lessonColors(accent: Color, dark: Boolean): LessonColors = if (dark) {
    val fill = mix(accent, 0.20f, Color(0xFF141519))
    LessonColors(fill, mix(accent, 0.55f, Color.White).copy(alpha = 0.17f).compositeOver(fill), mix(accent, 0.45f, Color.White))
} else {
    val fill = mix(accent, 0.09f, Color.White)
    LessonColors(fill, mix(accent, 0.18f, fill), mix(accent, 0.72f, Color.Black))
}

/**
 * The shared background of every lesson block: 1dp lines rising to the right, 8dp apart, clipped to
 * the rounded corners.
 */
fun Modifier.lessonHatch(colors: LessonColors, corner: Dp = 12.dp): Modifier =
    clip(RoundedCornerShape(corner)).drawWithCache {
        val width = 1.dp.toPx()
        // 8dp between lines is 8√2 along the top edge.
        val step = 8.dp.toPx() * sqrt(2f)
        onDrawBehind {
            drawRect(colors.fill)
            var x = step / 2
            while (x < size.width + size.height) {
                drawLine(colors.line, Offset(x, 0f), Offset(x - size.height, size.height), width)
                x += step
            }
        }
    }
