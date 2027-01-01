package io.lumus.android

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.progressSemantics
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.max
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

// Lumus's own controls, all drawn at the slant of the logo and of the pencil lines:
// a leaning bar is what is on or where you are, and pencil lines answer a touch.

/** How far a line at the logo's 62 degrees runs across for each step up. */
private const val SLOPE = 0.5317f

/** Top left, top right, bottom right, bottom left of a [w] by [h] bar; [lean] 1 is "/", -1 is "\". */
internal fun leanCorners(w: Float, h: Float, lean: Float): List<Offset> {
    val run = (h * SLOPE * lean).coerceIn(-w * .6f, w * .6f)
    val top = max(run, 0f)
    val bottom = max(-run, 0f)
    return listOf(Offset(top, 0f), Offset(w - bottom, 0f), Offset(w - top, h), Offset(bottom, h))
}

internal fun leanPath(size: Size, radius: Float, lean: Float = 1f, at: Offset = Offset.Zero): Path = Path().apply {
    val corners = leanCorners(size.width, size.height, lean).map { it + at }
    val r = minOf(radius, size.height / 2, size.width / 4)
    corners.forEachIndexed { i, corner ->
        fun toward(other: Offset) = (other - corner).let { corner + it * (r / it.getDistance().coerceAtLeast(r)) }
        val before = toward(corners[(i + 3) % 4])
        val after = toward(corners[(i + 1) % 4])
        if (i == 0) moveTo(before.x, before.y) else lineTo(before.x, before.y)
        quadraticTo(corner.x, corner.y, after.x, after.y)
    }
    close()
}

/** The leaning bar as a shape: the chosen day, a chip, a tab. */
data class Lean(val radius: Dp, val lean: Float = 1f) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline =
        Outline.Generic(leanPath(size, with(density) { radius.toPx() }, lean))
}

/**
 * The answer to a touch, in place of Android's ripple: pencil lines spread from the finger.
 * [ink] is for grounds whose text colour is not known where the touch is handled.
 */
data class Pencil(val ink: Color? = null) : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode = PencilNode(interactionSource, ink)
}

private class PencilNode(private val source: InteractionSource, private val ink: Color?) :
    Modifier.Node(), DrawModifierNode, CompositionLocalConsumerModifierNode {
    private val reach = Animatable(0f)
    private val strength = Animatable(0f)
    private var at = Offset.Zero
    private var focused by mutableStateOf(false)
    private var hovered by mutableStateOf(false)
    private var lines: Path? = null
    private var linesFor = Size.Zero

    override fun onAttach() {
        coroutineScope.launch {
            var spread: Job? = null
            var fade: Job? = null
            source.interactions.collect { touch ->
                when (touch) {
                    is PressInteraction.Press -> {
                        fade?.cancel()
                        at = touch.pressPosition
                        val still = currentValueOf(LocalReducedMotion)
                        spread = launch {
                            strength.snapTo(1f)
                            reach.snapTo(if (still) 1f else 0f)
                            reach.animateTo(1f, tween(260, easing = Motion.EmphasizedDecelerate))
                        }
                    }
                    // A quick tap still shows its lines before they go.
                    is PressInteraction.Release, is PressInteraction.Cancel -> {
                        val shown = spread
                        fade = launch {
                            shown?.join()
                            strength.animateTo(0f, tween(240))
                        }
                    }
                    is FocusInteraction.Focus -> focused = true
                    is FocusInteraction.Unfocus -> focused = false
                    is HoverInteraction.Enter -> hovered = true
                    is HoverInteraction.Exit -> hovered = false
                }
            }
        }
    }

    override fun ContentDrawScope.draw() {
        drawContent()
        val color = ink ?: currentValueOf(LocalContentColor)
        if (focused || hovered) drawRect(color, alpha = if (focused) .12f else .05f)
        val strong = strength.value
        if (strong == 0f) return
        if (linesFor != size) {
            lines = pencilLines(size, 6.dp.toPx())
            linesFor = size
        }
        val far = hypot(max(at.x, size.width - at.x), max(at.y, size.height - at.y))
        val radius = 30.dp.toPx() + far * 1.25f * reach.value
        drawRect(color, alpha = .05f * strong)
        drawPath(
            lines!!,
            Brush.radialGradient(0f to color, .6f to color, 1f to color.copy(alpha = 0f), center = at, radius = radius),
            alpha = (if (ink == null) .16f else .27f) * strong, style = Stroke(1.4.dp.toPx()),
        )
    }
}

private fun pencilLines(size: Size, gap: Float) = Path().apply {
    val run = size.height * SLOPE
    var x = 0f
    while (x < size.width + run) {
        moveTo(x, 0f)
        lineTo(x - run, size.height)
        x += gap
    }
}

/** Where a button's lines start, as a share of its width, so they stay off [words] in its middle; null without room. */
internal fun lineStart(width: Float, words: Float): Float? {
    val after = (width + words) / 2
    return (after / width * .86f + .04f).takeIf { width - after >= 36 }
}

/** The tapered lines of a course block on the one blue button, beside its [words], which are measured first. */
private fun Modifier.penned(color: Color, words: () -> Int) = drawWithCache {
    val from = lineStart(size.width / density, words() / density)
    val path = from?.let { hatchPath(size.width / density, size.height / density, Hatch(it, .86f)) }
    onDrawBehind { if (path != null) scale(density, density, Offset.Zero) { drawPath(path, color) } }
}

/** The body of every button: a block like the course blocks, blue and lined for the one main action. */
@Composable
internal fun ActionBlock(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier,
    fill: Color,
    ink: Color,
    height: Dp,
    style: TextStyle,
    side: Dp,
    main: Boolean = false,
    lined: Boolean = main,
    leading: ImageVector? = null,
    enabled: Boolean = true,
) {
    // A main action that cannot be used yet goes quiet, with words still dark enough to read.
    val waiting = main && !enabled
    val fill = if (waiting) lumus.soft else fill
    val ink = if (waiting) lumus.ink2 else ink
    val touch = remember { MutableInteractionSource() }
    val ground = remember(ink) { Pencil(ink) }
    var words by remember { mutableIntStateOf(0) }
    Box(
        modifier.alpha(if (enabled || main) 1f else .6f).heightIn(min = maxOf(height, 48.dp)).pressScale(touch, .98f)
            .clickable(touch, null, enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.matchParentSize().padding(vertical = ((48.dp - height) / 2).coerceAtLeast(0.dp))
                .clip(RoundedCornerShape(if (height < 50.dp) 14.dp else 18.dp)).background(fill)
                .then(if (lined && enabled) Modifier.penned(ink.copy(alpha = .34f)) { words } else Modifier)
                .indication(touch, ground),
        )
        Row(Modifier.padding(horizontal = side, vertical = 8.dp).onSizeChanged { words = it.width }, verticalAlignment = Alignment.CenterVertically) {
            if (leading != null) {
                Icon(leading, null, Modifier.size(18.dp), tint = ink)
                Spacer(Modifier.width(8.dp))
            }
            Text(text, style = style, color = ink, textAlign = TextAlign.Center)
        }
    }
}

/** Blue words that act. */
@Composable
fun LinkButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    contentPadding: PaddingValues = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
    content: @Composable RowScope.() -> Unit,
) = CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.primary) {
    ProvideTextStyle(MaterialTheme.typography.labelLarge) {
        Row(
            modifier.alpha(if (enabled) 1f else .6f).clip(RoundedCornerShape(14.dp))
                .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
                .heightIn(min = 48.dp).padding(contentPadding),
            Arrangement.Center, Alignment.CenterVertically, content = content,
        )
    }
}

/** An icon that acts; the icon inside names it. */
@Composable
fun IconTap(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable () -> Unit) = Box(
    modifier.size(48.dp).alpha(if (enabled) 1f else .6f).clip(RoundedCornerShape(16.dp))
        .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
    contentAlignment = Alignment.Center,
) { content() }

/** The switch: a lever that falls over to the other side. Without [onChange] the row around it is the control. */
@Composable
fun Lever(on: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true, onChange: ((Boolean) -> Unit)? = null) {
    val at by animateFloatAsState(
        if (on) 1f else 0f,
        if (LocalReducedMotion.current) tween(0) else spring(.58f, 420f), label = "lever",
    )
    val share = at.coerceIn(0f, 1f)
    val track = lerp(if (lumus.dark) lumus.nang else lumus.line, lumus.blue, share)
    val bar = lerp(lumus.ink2, lumus.onBlue, share)
    Box(
        modifier.then(
            if (onChange == null) Modifier
            else Modifier.toggleable(on, enabled = enabled, role = Role.Switch, onValueChange = onChange).sizeIn(48.dp, 48.dp),
        ).alpha(if (enabled) 1f else .6f),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(52.dp, 30.dp).clip(RoundedCornerShape(11.dp)).background(track)) {
            val thumb = Size(25.dp.toPx(), 20.dp.toPx())
            val inset = 5.dp.toPx()
            val x = inset + (size.width - thumb.width - 2 * inset) * at
            drawPath(leanPath(thumb, 4.5.dp.toPx(), 2 * at - 1, Offset(x, inset)), bar)
        }
    }
}

/** A statement to agree to. Round circles are kept for work to hand in. */
@Composable
fun TickBox(on: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val edge = lumus.ink2
    val fill = lumus.blue
    Box(modifier.size(28.dp, 22.dp).alpha(if (enabled) 1f else .6f), contentAlignment = Alignment.Center) {
        Canvas(Modifier.matchParentSize()) {
            if (on) drawPath(leanPath(size, 5.dp.toPx(), .6f), fill)
            else {
                val line = 1.8.dp.toPx()
                drawPath(leanPath(Size(size.width - line, size.height - line), 5.dp.toPx(), .6f, Offset(line / 2, line / 2)), edge, style = Stroke(line))
            }
        }
        if (on) Icon(icon("tick", width = 3f), null, Modifier.size(14.dp), tint = lumus.onBlue)
    }
}

/** One of several things that can each be on. */
@Composable
fun LeanChip(text: String, on: Boolean, onClick: () -> Unit) {
    val ground by animateFloatAsState(if (on) 1f else 0f, tween(fadeDuration(Motion.FastMs, LocalReducedMotion.current)), label = "chip")
    val ink = if (on) lumus.onBlue else lumus.ink
    val touch = remember { MutableInteractionSource() }
    Box(
        Modifier.pressScale(touch, .96f).toggleable(on, touch, null, role = Role.Checkbox) { onClick() }.heightIn(min = 48.dp),
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.matchParentSize().padding(vertical = 5.dp).clip(Lean(9.dp)).background(lerp(lumus.soft, lumus.blue, ground))
            .indication(touch, remember(ink) { Pencil(ink) }))
        Text(text, Modifier.padding(horizontal = 22.dp, vertical = 8.dp), style = MaterialTheme.typography.labelLarge, color = ink)
    }
}

/** Work going on, as a row of pencil strokes filling up; without [progress] a wave runs through them. */
@Composable
fun Strokes(modifier: Modifier = Modifier, progress: Float? = null) {
    val reduced = LocalReducedMotion.current
    val wave = if (progress != null || reduced) null else rememberInfiniteTransition(label = "strokes")
        .animateFloat(-.2f, 1.2f, infiniteRepeatable(tween(1300, easing = LinearEasing), RepeatMode.Restart), label = "wave")
    val off = if (lumus.dark) lumus.nang else lumus.line
    val blue = lumus.blue
    Canvas(modifier.height(12.dp).then(if (progress == null) Modifier.progressSemantics() else Modifier.progressSemantics(progress))) {
        val step = 8.dp.toPx()
        val count = ((size.width - size.height * SLOPE) / step).toInt().coerceAtLeast(1)
        strokes(count, step, 3.dp.toPx()) { share ->
            lerp(off, blue, when {
                progress != null -> if (progress > 0f && share <= progress) 1f else 0f
                wave == null -> .5f
                else -> bump(share - wave.value)
            })
        }
    }
}

/** 1 at 0, falling away on both sides. */
private fun bump(away: Float) = exp(-away * away * 60)

private fun DrawScope.strokes(count: Int, step: Float, width: Float, color: (Float) -> Color) {
    val run = (size.height - width) * SLOPE
    for (i in 0 until count) {
        val x = width / 2 + i * step
        drawLine(color(if (count == 1) 1f else i / (count - 1f)), Offset(x + run, width / 2), Offset(x, size.height - width / 2), width, StrokeCap.Round)
    }
}

/** Pull to refresh with the logo's three bars filling up as the page comes down. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Refreshable(isRefreshing: Boolean, onRefresh: () -> Unit, modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    val state = rememberPullToRefreshState()
    PullToRefreshBox(isRefreshing, onRefresh, modifier, state, indicator = {
        if (isRefreshing || state.distanceFraction > 0f) {
            val wave = if (!isRefreshing || LocalReducedMotion.current) null else rememberInfiniteTransition(label = "refresh")
                .animateFloat(-.5f, 1.5f, infiniteRepeatable(tween(900, easing = LinearEasing)), label = "wave")
            val off = if (lumus.dark) lumus.ink3 else lumus.line
            val blue = lumus.blue
            Canvas(
                Modifier.align(Alignment.TopCenter).graphicsLayer {
                    translationY = (state.distanceFraction.coerceAtMost(1.4f) * 56 - 40).dp.toPx()
                    alpha = (state.distanceFraction * 2).coerceIn(0f, 1f)
                }.background(lumus.nang, RoundedCornerShape(14.dp)).border(1.dp, lumus.line, RoundedCornerShape(14.dp))
                    .padding(horizontal = 13.dp, vertical = 11.dp).size(28.dp, 18.dp).then(if (isRefreshing) Modifier.progressSemantics() else Modifier),
            ) {
                strokes(3, 8.dp.toPx(), 4.dp.toPx()) { share ->
                    lerp(off, blue, if (wave != null) bump((share - wave.value) * .5f)
                    else (state.distanceFraction * 3 - share * 2).coerceIn(0f, 1f))
                }
            }
        }
    }, content = content)
}

/** A page that comes up from the bottom edge; its handle is the logo's three bars. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LumusSheet(
    dismiss: () -> Unit,
    state: SheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
    properties: ModalBottomSheetProperties = ModalBottomSheetProperties(),
    content: @Composable ColumnScope.() -> Unit,
) = ModalBottomSheet(
    onDismissRequest = dismiss, sheetState = state, properties = properties,
    shape = RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp), containerColor = lumus.sheet,
    dragHandle = {
        val mark = lumus.ink3
        Canvas(Modifier.padding(top = 14.dp, bottom = 12.dp).size(26.dp, 12.dp)) { strokes(3, 9.dp.toPx(), 3.dp.toPx()) { mark } }
    },
    content = content,
)

/** A question or a short form in the middle of the screen; [actions] share the last line. */
@Composable
fun LumusDialog(dismiss: () -> Unit, title: String, actions: @Composable (part: Modifier) -> Unit, body: @Composable ColumnScope.() -> Unit) = Dialog(dismiss) {
    CompositionLocalProvider(LocalContentColor provides lumus.ink) {
        Column(
            Modifier.widthIn(max = 440.dp).fillMaxWidth().clip(RoundedCornerShape(26.dp)).background(lumus.sheet)
                .border(1.dp, if (lumus.dark) lumus.line else Color.Transparent, RoundedCornerShape(26.dp)).padding(22.dp),
        ) {
            Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            Column(Modifier.weight(1f, fill = false).padding(top = 8.dp, bottom = 20.dp), content = body)
            if (LocalDensity.current.fontScale > 1.3f) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { actions(Modifier.fillMaxWidth()) }
            else Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { actions(Modifier.weight(1f)) }
        }
    }
}

/** Asks once before something that matters; [danger] is for what cannot be taken back. */
@Composable
fun AskFirst(title: String, text: String, action: String, dismiss: () -> Unit, danger: Boolean = true, stay: String = "Huỷ", run: () -> Unit) =
    LumusDialog(dismiss, title, { part ->
        Pill(stay, dismiss, part, height = 50.dp)
        Pill(action, { dismiss(); run() }, part, primary = true, height = 50.dp, danger = danger)
    }) {
        Text(text, Modifier.verticalScroll(rememberScrollState()), style = MaterialTheme.typography.bodyMedium, color = lumus.ink2)
    }

/** The choices that drop from a button. */
@Composable
fun LumusMenu(open: Boolean, dismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) = DropdownMenu(
    open, dismiss, shape = RoundedCornerShape(18.dp), containerColor = if (lumus.dark) lumus.soft else lumus.sheet,
    border = androidx.compose.foundation.BorderStroke(1.dp, lumus.line), shadowElevation = 10.dp, content = content,
)

@Composable
fun MenuLine(text: String, iconName: String? = null, on: Boolean = false, onClick: () -> Unit) = Row(
    Modifier.padding(horizontal = 6.dp).clip(RoundedCornerShape(12.dp)).clickable(role = Role.Button, onClick = onClick)
        .fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 12.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    if (iconName != null) Icon(icon(iconName), null, Modifier.padding(end = 12.dp).size(20.dp), tint = lumus.ink2)
    Text(text, Modifier.weight(1f, fill = false), style = MaterialTheme.typography.bodyLarge, color = if (on) lumus.blue else lumus.ink,
        fontWeight = if (on) FontWeight.SemiBold else null)
}
