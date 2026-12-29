package io.lumus.android

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin

// The course block: a pale paper in the course's colour with tapered pencil lines.

/** [Next] is the only one with a shadow, [Exam] is solid, [Finished] is faded and unlined. */
enum class BlockKind { Normal, Next, Exam, Finished }

/** Where the lines start ([from], 0 to 1 across the block) and how much the run across counts over the run down. */
data class Hatch(val from: Float, val across: Float)

data class BlockPaint(
    val start: Color, val end: Color, val text: Color, val ring: Color,
    val line: Color, val tick: Color, val tickRing: Color,
)

/** [accent] mixed into [other], as CSS color-mix does in sRGB. */
private fun mix(accent: Color, share: Float, other: Color) = accent.copy(alpha = share).compositeOver(other)

/** The colours of course [index]; null is a task that belongs to no course. */
fun blockPaint(index: Int?, kind: BlockKind, dark: Boolean): BlockPaint {
    val paper = index?.let { SUBJECT_DARK[it % SUBJECT_DARK.size] } ?: Color(0xFFE6E9F0)
    val ink = index?.let { SUBJECT_LIGHT[it % SUBJECT_LIGHT.size] } ?: Color(0xFF273043)
    val sheet = if (dark) Color(0xFF0F1218) else Color.White
    val g1 = if (dark) mix(ink, 0.38f, Color(0xFF141923)) else mix(paper, 0.5f, Color.White)
    val g2 = if (dark) mix(ink, 0.62f, Color(0xFF181E29)) else paper
    val own = if (dark) paper else ink
    val tickRing = if (dark) mix(paper, 0.30f, ink) else mix(ink, 0.54f, paper)
    val base = BlockPaint(g1, g2, own, own.copy(alpha = 0.07f), own.copy(alpha = if (dark) 0.21f else 0.27f), g1, tickRing)
    return when (kind) {
        BlockKind.Normal, BlockKind.Next -> base
        BlockKind.Exam -> {
            val fill = if (dark) paper else ink
            val text = if (dark) ink else paper
            // On the solid ground the lines are fainter, or the text loses its contrast over them.
            base.copy(start = fill, end = fill, text = text, line = text.copy(alpha = 0.21f))
        }
        BlockKind.Finished -> {
            val fill = mix(g2, if (dark) 0.42f else 0.38f, sheet)
            base.copy(start = fill, end = fill, text = mix(own, if (dark) 0.70f else 0.90f, sheet), ring = Color.Transparent, line = Color.Transparent)
        }
    }
}

/**
 * The tapered lines of a [w] by [h] block in dp, each a polygon of x, y pairs: a port of net() in the
 * design's khoi.py. They are nothing where the text is and thickest at the bottom right.
 */
fun hatchLines(w: Float, h: Float, hatch: Hatch): List<FloatArray> {
    val gap = 5.8f
    val thickest = 1.75f
    val angle = Math.toRadians(62.0)
    val dx = cos(angle).toFloat()
    val dy = -sin(angle).toFloat()
    val nx = -dy
    val ny = dx
    val corners = listOf(0f to 0f, 0f to h, w to 0f, w to h).map { (x, y) -> nx * x + ny * y }
    var s = corners.min() - gap
    val last = corners.max() + gap
    val out = mutableListOf<FloatArray>()
    while (s < last) {
        val x0 = (0 - nx * s) / dx
        val x1 = (w - nx * s) / dx
        val y0 = (0 - ny * s) / dy
        val y1 = (h - ny * s) / dy
        val from = max(min(x0, x1), min(y0, y1)) - 4
        val to = min(max(x0, x1), max(y0, y1)) + 4
        if (to > from) {
            val n = max(4, ((to - from) / 16).toInt())
            val points = FloatArray((n + 1) * 4)
            var widest = 0f
            for (i in 0..n) {
                val t = from + (to - from) * i / n
                val x = nx * s + dx * t
                val y = ny * s + dy * t
                val u = ((x / w * hatch.across + y / h * (1 - hatch.across) - hatch.from) / (1 - hatch.from)).coerceIn(0f, 1f)
                val k = thickest * u.pow(1.3f) / 2
                points[i * 2] = x + nx * k
                points[i * 2 + 1] = y + ny * k
                // The other side runs backwards, to close the outline.
                val back = (2 * n + 1 - i) * 2
                points[back] = x - nx * k
                points[back + 1] = y - ny * k
                widest = max(widest, hypot(2 * k * nx, 2 * k * ny))
            }
            if (widest > 0.14f) out += points
        }
        s += gap
    }
    return out
}

/** Lines depend only on size, so a scrolling list builds each size once. */
private val hatchCache = object : LinkedHashMap<Triple<Float, Float, Hatch>, Path>(32, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Triple<Float, Float, Hatch>, Path>?) = size > 48
}

private fun hatchPath(w: Float, h: Float, hatch: Hatch): Path = hatchCache.getOrPut(Triple(w, h, hatch)) {
    Path().apply {
        for (p in hatchLines(w, h, hatch)) {
            moveTo(p[0], p[1])
            for (i in 2 until p.size step 2) lineTo(p[i], p[i + 1])
            close()
        }
    }
}

/** The block's ground: shadow for the next one, then gradient, lines and the 1dp inner ring. */
fun Modifier.courseBlock(paint: BlockPaint, kind: BlockKind, radius: Dp, hatch: Hatch, dark: Boolean): Modifier {
    val shape = RoundedCornerShape(radius)
    val shadowed = if (kind != BlockKind.Next) this else this
        .dropShadow(shape, Shadow(radius = 2.dp, color = Color(0x12142846), offset = DpOffset(0.dp, 1.dp)))
        .dropShadow(shape, Shadow(radius = 20.dp, spread = (-12).dp, color = if (dark) Color.Black else paint.text.copy(alpha = 0.42f), offset = DpOffset(0.dp, 12.dp)))
    return shadowed.clip(shape).drawWithCache {
        // CSS linear-gradient(150deg): the line through the centre that reaches the two far corners.
        val dir = Offset(0.5f, 0.866f)
        val half = (0.5f * size.width + 0.866f * size.height) / 2
        val centre = Offset(size.width / 2, size.height / 2)
        val brush = Brush.linearGradient(
            0f to paint.start, 0.82f to paint.end, 1f to paint.end,
            start = centre - dir * half, end = centre + dir * half,
        )
        val path = if (paint.line.alpha == 0f) null else hatchPath(size.width / density, size.height / density, hatch)
        onDrawBehind {
            drawRect(brush)
            if (path != null) scale(density, density, Offset.Zero) { drawPath(path, paint.line) }
        }
    }.border(1.dp, paint.ring, shape)
}

/** The one course block; everything inside is written in the block's own colour. */
@Composable
fun CourseBlock(
    course: Int?,
    kind: BlockKind,
    radius: Dp,
    hatch: Hatch,
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    content: @Composable BoxScope.() -> Unit,
) {
    val dark = lumus.dark
    val paint = remember(course, kind, dark) { blockPaint(course, kind, dark) }
    val interaction = remember { MutableInteractionSource() }
    var m = modifier.domPerch()
    if (onClick != null) m = m.pressScale(interaction, 0.98f)
    m = m.courseBlock(paint, kind, radius, hatch, dark)
    if (onClick != null) m = m.clickable(interaction, androidx.compose.material3.ripple(), role = Role.Button, onClick = onClick)
    CompositionLocalProvider(LocalContentColor provides paint.text) { Box(m, propagateMinConstraints = false, content = content) }
}
