package io.lumus.android

import android.content.Context
import android.database.ContentObserver
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import kotlin.math.roundToInt
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

val LocalReducedMotion = staticCompositionLocalOf { false }

object Motion {
    const val FastMs = 150
    const val MediumMs = 220
    const val ScreenMs = 220
    const val ExitMs = 160

    val EmphasizedDecelerate = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1.0f)
    val EmphasizedAccelerate = CubicBezierEasing(0.3f, 0.0f, 0.8f, 0.15f)
    val StandardEasing = CubicBezierEasing(0.2f, 0.0f, 0.0f, 1.0f)

    val PillSpring = spring<Float>(dampingRatio = 0.85f, stiffness = 520f)
    val PressSpring = spring<Float>(dampingRatio = 0.8f, stiffness = 680f)
    val SpotlightSpring = spring<Float>(dampingRatio = 0.88f, stiffness = 420f)
}

fun isReducedMotionScale(scale: Float): Boolean = scale == 0f

fun motionDuration(baseMs: Int, reduced: Boolean): Int = if (reduced) 0 else baseMs

fun fadeDuration(baseMs: Int, reduced: Boolean): Int = if (reduced) minOf(baseMs, 100) else baseMs

fun screenDirection(previousDepth: Int, targetDepth: Int): Int = targetDepth.compareTo(previousDepth)

fun tabDirection(from: Tab, to: Tab): Int = to.ordinal.compareTo(from.ordinal)

fun dateDirection(from: LocalDate, to: LocalDate): Int = to.compareTo(from).coerceIn(-1, 1)

fun screenTransitionKey(screen: Screen): String = when (screen) {
    Screen.Home -> "home"
    Screen.Setup -> "setup"
    Screen.Welcome -> "welcome"
    Screen.Connect -> "connect"
    Screen.Notices -> "notices"
    Screen.Settings -> "settings"
    Screen.Alerts -> "alerts"
    Screen.Accounts -> "accounts"
    Screen.Week -> "week"
    Screen.Exams -> "exams"
    is Screen.Article -> "post:${screen.post.link}"
    is Screen.Reader -> "reader:${screen.notice.at}:${screen.notice.link}"
    is Screen.Detail -> "detail:${screen.item.site}:${screen.item.id}"
    is Screen.Task -> "task:${screen.task.id}"
    is Screen.Subject -> "subject:${screen.info.site}:${screen.info.id}"
    is Screen.ScanReview -> "scan-review"
    is Screen.Assistant -> if (screen.ask) "ask" else "capture"
    is Screen.Login -> "login:${screen.site.key}"
    GuideScreen.Topics -> "guide:topics"
    GuideScreen.Privacy -> "guide:privacy"
    is GuideScreen.Article -> "guide:article:${screen.index}"
}

private fun readAnimatorScale(context: Context): Float = runCatching {
    Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f)
}.getOrDefault(1f)

@Composable
fun rememberReducedMotion(): Boolean {
    val context = LocalContext.current
    var reduced by remember(context) { mutableStateOf(isReducedMotionScale(readAnimatorScale(context))) }
    DisposableEffect(context) {
        val resolver = context.contentResolver
        val uri = runCatching { Settings.Global.getUriFor(Settings.Global.ANIMATOR_DURATION_SCALE) }.getOrNull()
        val observer = object : ContentObserver(Handler(Looper.getMainLooper())) {
            override fun onChange(selfChange: Boolean) {
                reduced = isReducedMotionScale(readAnimatorScale(context))
            }
        }
        if (uri != null) {
            runCatching { resolver.registerContentObserver(uri, false, observer) }
        }
        onDispose {
            if (uri != null) {
                runCatching { resolver.unregisterContentObserver(observer) }
            }
        }
    }
    return reduced
}

fun performLightHaptic(view: View) {
    runCatching { view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK) }
}

fun Modifier.pressScale(interactionSource: InteractionSource, pressedScale: Float = 0.97f): Modifier = composed {
    val reduced = LocalReducedMotion.current
    val pressed by interactionSource.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (pressed && !reduced) pressedScale else 1f,
        animationSpec = if (reduced) tween(0) else Motion.PressSpring,
        label = "pressScale",
    )
    graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}

fun directionalScreenTransition(direction: Int, reduced: Boolean): ContentTransform {
    if (reduced || direction == 0) {
        return fadeIn(tween(fadeDuration(180, reduced))) togetherWith
            fadeOut(tween(fadeDuration(120, reduced)))
    }
    return if (direction > 0) {
        (slideInHorizontally(tween(Motion.ScreenMs, easing = Motion.EmphasizedDecelerate)) { (it * 0.14f).roundToInt() } +
            fadeIn(tween(200, easing = Motion.EmphasizedDecelerate))) togetherWith
            (slideOutHorizontally(tween(Motion.ExitMs, easing = Motion.EmphasizedAccelerate)) { (-it * 0.06f).roundToInt() } +
                fadeOut(tween(Motion.ExitMs)))
    } else {
        (slideInHorizontally(tween(Motion.ScreenMs, easing = Motion.EmphasizedDecelerate)) { (-it * 0.10f).roundToInt() } +
            fadeIn(tween(200, easing = Motion.EmphasizedDecelerate))) togetherWith
            (slideOutHorizontally(tween(Motion.ExitMs, easing = Motion.EmphasizedAccelerate)) { (it * 0.14f).roundToInt() } +
                fadeOut(tween(Motion.ExitMs)))
    }
}

fun directionalSlideTransition(
    direction: Int,
    reduced: Boolean,
    distanceFraction: Float = 0.06f,
    durationMs: Int = 180,
): ContentTransform {
    if (reduced || direction == 0) {
        return fadeIn(tween(fadeDuration(durationMs, reduced))) togetherWith
            fadeOut(tween(fadeDuration(120, reduced)))
    }
    val sign = if (direction > 0) 1 else -1
    val exitMs = (durationMs * 0.72f).roundToInt().coerceAtLeast(100)
    return (slideInHorizontally(tween(durationMs, easing = Motion.EmphasizedDecelerate)) { (it * distanceFraction * sign).roundToInt() } +
        fadeIn(tween(durationMs, easing = Motion.EmphasizedDecelerate))) togetherWith
        (slideOutHorizontally(tween(exitMs, easing = Motion.EmphasizedAccelerate)) { (-it * distanceFraction * 0.6f * sign).roundToInt() } +
            fadeOut(tween(exitMs)))
}

fun expandSectionEnter(reduced: Boolean): EnterTransition =
    if (reduced) {
        fadeIn(tween(fadeDuration(120, true)))
    } else {
        expandVertically(
            animationSpec = tween(Motion.MediumMs, easing = Motion.EmphasizedDecelerate),
            expandFrom = Alignment.Top,
        ) + fadeIn(tween(Motion.FastMs, easing = Motion.StandardEasing))
    }

fun shrinkSectionExit(reduced: Boolean): ExitTransition =
    if (reduced) {
        fadeOut(tween(fadeDuration(100, true)))
    } else {
        shrinkVertically(
            animationSpec = tween(Motion.ExitMs, easing = Motion.EmphasizedAccelerate),
            shrinkTowards = Alignment.Top,
        ) + fadeOut(tween(120, easing = Motion.EmphasizedAccelerate))
    }

/** Shared horizontal sliding pill indicator for equal or weighted tracks (tabs, segmented controls). */
@Composable
fun SlidingPillTrack(
    selectedIndex: Int,
    itemCount: Int,
    pillColor: Color,
    modifier: Modifier = Modifier,
    verticalInset: Dp = 0.dp,
    horizontalInset: Dp = 0.dp,
    content: @Composable RowScope.(slotModifier: (index: Int) -> Modifier) -> Unit,
) {
    val reduced = LocalReducedMotion.current
    val offsets = remember(itemCount) { FloatArray(itemCount) }
    val widths = remember(itemCount) { FloatArray(itemCount) }
    val placed = remember(itemCount) { BooleanArray(itemCount) }
    var layoutTick by remember(itemCount) { mutableIntStateOf(0) }
    val pillX = remember { Animatable(0f) }
    val pillW = remember { Animatable(0f) }
    var initialized by remember(itemCount) { mutableStateOf(false) }
    var lastSelected by remember(itemCount) { mutableIntStateOf(selectedIndex) }

    LaunchedEffect(selectedIndex, layoutTick, reduced, itemCount) {
        if (selectedIndex !in 0 until itemCount || !placed[selectedIndex]) return@LaunchedEffect
        val targetX = offsets[selectedIndex]
        val targetW = widths[selectedIndex]
        val shouldSnap = !initialized || reduced || (selectedIndex == lastSelected && !pillX.isRunning && !pillW.isRunning)
        lastSelected = selectedIndex
        if (shouldSnap) {
            pillX.snapTo(targetX)
            pillW.snapTo(targetW)
            initialized = true
        } else {
            coroutineScope {
                launch { pillX.animateTo(targetX, Motion.PillSpring) }
                launch { pillW.animateTo(targetW, Motion.PillSpring) }
            }
        }
    }

    Row(
        modifier = modifier.drawBehind {
            val valid = selectedIndex in 0 until itemCount
            val hasLayout = valid && placed[selectedIndex]
            if (valid && (initialized || hasLayout)) {
                val drawX = if (initialized) pillX.value else offsets[selectedIndex]
                val drawW = if (initialized) pillW.value else widths[selectedIndex]
                if (drawW > 0f) {
                    val hx = horizontalInset.toPx()
                    val vy = verticalInset.toPx()
                    val w = (drawW - hx * 2f).coerceAtLeast(0f)
                    val h = (size.height - vy * 2f).coerceAtLeast(0f)
                    if (w > 0f && h > 0f) {
                        val radius = h / 2f
                        drawRoundRect(
                            color = pillColor,
                            topLeft = Offset(drawX + hx, vy),
                            size = Size(w, h),
                            cornerRadius = CornerRadius(radius, radius),
                        )
                    }
                }
            }
        },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        content { index ->
            Modifier.onPlaced { coords ->
                if (index in 0 until itemCount) {
                    val x = coords.positionInParent().x
                    val w = coords.size.width.toFloat()
                    if (!placed[index] || offsets[index] != x || widths[index] != w) {
                        offsets[index] = x
                        widths[index] = w
                        placed[index] = true
                        layoutTick++
                    }
                }
            }
        }
    }
}
