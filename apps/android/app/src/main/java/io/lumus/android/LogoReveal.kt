package io.lumus.android

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first

const val INTRO_LOGO_MS = 1150
const val SPLASH_ASSEMBLY_MS = 560L
const val SPLASH_HOLD_MS = 80L
const val SPLASH_FADE_MS = 200L
const val SPLASH_TOTAL_MS = SPLASH_ASSEMBLY_MS + SPLASH_HOLD_MS + SPLASH_FADE_MS

data class LogoStage(
    val badgeScale: Float,
    val badgeAlpha: Float,
    val haloAlpha: Float,
    val left: Float,
    val center: Float,
    val right: Float,
    val base: Float,
    val sheen: Float,
    val wordmarkAlpha: Float,
    val wordmarkShift: Float,
)

private fun easeOutCubic(raw: Float): Float {
    val x = raw.coerceIn(0f, 1f)
    val inv = 1f - x
    return 1f - inv * inv * inv
}

private fun windowProgress(t: Float, start: Float, end: Float): Float =
    easeOutCubic((t - start) / (end - start))

fun logoStage(progress: Float, coldStart: Boolean = false): LogoStage {
    val t = progress.coerceIn(0f, 1f)
    val badge = windowProgress(t, 0.00f, 0.24f)
    val haloRise = windowProgress(t, 0.12f, 0.55f)
    val haloSettle = easeOutCubic(((t - 0.55f) / 0.45f).coerceIn(0f, 1f))
    val haloAlpha = haloRise * (1f - 0.35f * haloSettle)
    val sheenRaw = ((t - 0.54f) / 0.36f).coerceIn(0f, 1f)
    val wordmark = windowProgress(t, 0.42f, 0.72f)
    return LogoStage(
        badgeScale = if (coldStart) 0.92f + 0.08f * badge else 0.86f + 0.14f * badge,
        badgeAlpha = if (coldStart) 1f else badge,
        haloAlpha = haloAlpha,
        left = windowProgress(t, 0.08f, 0.36f),
        center = windowProgress(t, 0.15f, 0.44f),
        right = windowProgress(t, 0.22f, 0.52f),
        base = windowProgress(t, 0.34f, 0.58f),
        sheen = sheenRaw,
        wordmarkAlpha = wordmark,
        wordmarkShift = 1f - wordmark,
    )
}

fun splashExitAlpha(exitProgress: Float): Float = 1f - easeOutCubic(exitProgress)

fun splashExitScale(exitProgress: Float): Float = 1f + 0.04f * easeOutCubic(exitProgress)

fun splashOverlayAlpha(elapsedMs: Long): Float {
    val fadeStart = SPLASH_ASSEMBLY_MS + SPLASH_HOLD_MS
    if (elapsedMs <= fadeStart) return 1f
    val x = ((elapsedMs - fadeStart).toFloat() / SPLASH_FADE_MS.toFloat()).coerceIn(0f, 1f)
    return splashExitAlpha(x)
}

fun splashOverlayScale(elapsedMs: Long): Float {
    val fadeStart = SPLASH_ASSEMBLY_MS + SPLASH_HOLD_MS
    if (elapsedMs <= fadeStart) return 1f
    val x = ((elapsedMs - fadeStart).toFloat() / SPLASH_FADE_MS.toFloat()).coerceIn(0f, 1f)
    return splashExitScale(x)
}

private val BADGE_TOP = Color(0xFF09278A)
private val BADGE_BOTTOM = Color(0xFF205DEA)
private val SLANT_CYAN = Color(0xFF89E3FF)
private val SLANT_WHITE = Color(0xFFFFFFFF)
private val BASE_BLUE = Color(0xFF43A4FF)

private fun Path.setQuad(
    x0: Float, y0: Float,
    x1: Float, y1: Float,
    x2: Float, y2: Float,
    x3: Float, y3: Float,
    unit: Float,
    dx: Float = 0f,
    dy: Float = 0f,
) {
    reset()
    moveTo((x0 + dx) * unit, (y0 + dy) * unit)
    lineTo((x1 + dx) * unit, (y1 + dy) * unit)
    lineTo((x2 + dx) * unit, (y2 + dy) * unit)
    lineTo((x3 + dx) * unit, (y3 + dy) * unit)
    close()
}

@Composable
fun LumusLogoMark(
    progress: () -> Float,
    modifier: Modifier = Modifier,
    size: Dp = 80.dp,
    showHalo: Boolean = true,
    coldStart: Boolean = false,
) {
    val dark = lumus.dark
    val clip = remember { Path() }
    val piece = remember { Path() }
    Canvas(modifier.size(size)) {
        val st = logoStage(progress(), coldStart = coldStart)
        val dim = this.size.minDimension
        val unit = dim / 64f
        val center = Offset(this.size.width / 2f, this.size.height / 2f)
        val badgeOrigin = Offset(center.x - 32f * unit, center.y - 32f * unit)
        val badgeSize = Size(64f * unit, 64f * unit)
        val corner = CornerRadius(15f * unit, 15f * unit)

        if (showHalo && st.haloAlpha > 0.001f) {
            val haloColor = if (dark) Color(0xFF3E7BFF) else Color(0xFF205DEA)
            val haloPeak = if (dark) 0.28f else 0.18f
            val radius = 50f * unit
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(haloColor.copy(alpha = haloPeak * st.haloAlpha), Color.Transparent),
                    center = center,
                    radius = radius,
                ),
                radius = radius,
                center = center,
            )
        }

        if (st.badgeAlpha <= 0.001f) return@Canvas

        withTransform({
            scale(scaleX = st.badgeScale, scaleY = st.badgeScale, pivot = center)
            translate(left = badgeOrigin.x, top = badgeOrigin.y)
        }) {
            clip.reset()
            clip.addRoundRect(RoundRect(Rect(Offset.Zero, badgeSize), corner))
            drawRoundRect(
                brush = Brush.linearGradient(
                    colors = listOf(
                        BADGE_TOP.copy(alpha = st.badgeAlpha),
                        BADGE_BOTTOM.copy(alpha = st.badgeAlpha),
                    ),
                    start = Offset.Zero,
                    end = Offset(25.6f * unit, 64f * unit),
                ),
                topLeft = Offset.Zero,
                size = badgeSize,
                cornerRadius = corner,
            )

            clipPath(clip) {
                if (st.left > 0.001f) {
                    val m = 1f - st.left
                    piece.setQuad(10f, 43f, 21f, 17f, 32f, 12f, 21f, 38f, unit, -5.5f * m, 13f * m)
                    drawPath(piece, SLANT_CYAN.copy(alpha = st.left * st.badgeAlpha))
                }
                if (st.center > 0.001f) {
                    val m = 1f - st.center
                    piece.setQuad(21f, 45f, 32f, 19f, 43f, 14f, 32f, 40f, unit, -5.5f * m, 13f * m)
                    drawPath(piece, SLANT_WHITE.copy(alpha = st.center * st.badgeAlpha))
                }
                if (st.right > 0.001f) {
                    val m = 1f - st.right
                    piece.setQuad(32f, 47f, 43f, 21f, 54f, 16f, 43f, 42f, unit, -5.5f * m, 13f * m)
                    drawPath(piece, SLANT_CYAN.copy(alpha = st.right * st.badgeAlpha))
                }
                if (st.base > 0.001f) {
                    val m = 1f - st.base
                    piece.setQuad(32f, 47f, 43f, 42f, 53f, 47f, 42f, 52f, unit, 0f, 6.5f * m)
                    drawPath(piece, BASE_BLUE.copy(alpha = st.base * st.badgeAlpha))
                }
                if (st.sheen > 0f && st.sheen < 1f) {
                    val bandX = -26f + 116f * st.sheen
                    val envelope = kotlin.math.sin(st.sheen * Math.PI).toFloat()
                    piece.setQuad(bandX, 64f, bandX + 27f, 0f, bandX + 41f, 0f, bandX + 14f, 64f, unit)
                    drawPath(
                        piece,
                        Brush.linearGradient(
                            colors = listOf(
                                Color.Transparent,
                                Color.White.copy(alpha = 0.28f * envelope * st.badgeAlpha),
                                Color.Transparent,
                            ),
                            start = Offset(bandX * unit, 32f * unit),
                            end = Offset((bandX + 28f) * unit, 32f * unit),
                        ),
                    )
                }
            }

            drawRoundRect(
                color = Color.White.copy(alpha = 0.16f * st.badgeAlpha),
                topLeft = Offset(0.5f * unit, 0.5f * unit),
                size = Size(63f * unit, 63f * unit),
                cornerRadius = CornerRadius(14.5f * unit, 14.5f * unit),
                style = Stroke(width = 1f * unit),
            )
        }
    }
}

@Composable
fun LaunchSplashOverlay(
    visible: Boolean,
    contentMounted: Boolean,
    onMountContent: () -> Unit,
    onFinished: () -> Unit,
) {
    if (!visible) return
    val reduced = LocalReducedMotion.current
    val assembly = remember { Animatable(0f) }
    val exit = remember { Animatable(0f) }
    val isMounted by rememberUpdatedState(contentMounted)
    LaunchedEffect(reduced) {
        if (reduced) {
            onFinished()
            return@LaunchedEffect
        }
        assembly.snapTo(0f)
        exit.snapTo(0f)
        // Let frame 0 draw the visible badge before starting the animation clock.
        withFrameNanos {}
        assembly.animateTo(
            targetValue = 1f,
            animationSpec = tween(durationMillis = SPLASH_ASSEMBLY_MS.toInt(), easing = LinearEasing),
        )
        // Mount AppContent only after assembly finishes, behind the opaque static splash.
        onMountContent()
        snapshotFlow { isMounted }.first { it }
        withFrameNanos {}
        withFrameNanos {}
        delay(SPLASH_HOLD_MS)
        exit.animateTo(
            targetValue = 1f,
            animationSpec = tween(durationMillis = SPLASH_FADE_MS.toInt(), easing = LinearEasing),
        )
        onFinished()
    }
    if (reduced) return
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = Modifier
            .fillMaxSize()
            .graphicsLayer {
                alpha = splashExitAlpha(exit.value)
                val s = splashExitScale(exit.value)
                scaleX = s
                scaleY = s
            }
            .background(MaterialTheme.colorScheme.background)
            .clickable(interactionSource = interaction, indication = null, onClick = onFinished),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            LumusLogoMark(
                progress = { assembly.value },
                size = 92.dp,
                showHalo = true,
                coldStart = true,
            )
            Spacer(Modifier.height(16.dp))
            Text(
                "Lumus",
                style = MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.SemiBold),
                color = MaterialTheme.colorScheme.onBackground,
                modifier = Modifier.graphicsLayer {
                    val st = logoStage(assembly.value, coldStart = true)
                    alpha = st.wordmarkAlpha
                    translationY = st.wordmarkShift * 10.dp.toPx()
                },
            )
        }
    }
}
