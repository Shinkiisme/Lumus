package io.lumus.android

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.isSpecified
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

// Lumus's own controls: round blocks for what acts, a thread with a light (see Thread.kt) for what is
// chosen or going on. A touch lights the ground under the finger and lets it sink. Slanted lines are
// kept for courses.

/**
 * The answer to a touch, in place of Android's ripple: a warm light under the finger.
 * [ink] is for grounds whose text colour is not known where the touch is handled.
 */
data class Press(val ink: Color? = null) : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode = PressNode(interactionSource, ink)
}

private val warm = Color(0xFFFFDB5C)

private class PressNode(private val source: InteractionSource, private val ink: Color?) :
    Modifier.Node(), DrawModifierNode, CompositionLocalConsumerModifierNode {
    private val strength = Animatable(0f)
    private var at = Offset.Unspecified
    private var focused by mutableStateOf(false)
    private var hovered by mutableStateOf(false)

    override fun onAttach() {
        coroutineScope.launch {
            var shown: Job? = null
            var fade: Job? = null
            source.interactions.collect { touch ->
                when (touch) {
                    is PressInteraction.Press -> {
                        fade?.cancel()
                        at = touch.pressPosition
                        shown = launch { strength.animateTo(1f, tween(80)) }
                    }
                    // A quick tap is still seen before it goes.
                    is PressInteraction.Release, is PressInteraction.Cancel -> {
                        val before = shown
                        fade = launch {
                            before?.join()
                            strength.animateTo(0f, tween(360))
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
        val color = ink ?: currentValueOf(LocalContentColor)
        if (focused || hovered) drawRect(color, alpha = if (focused) .12f else .05f)
        if (strength.value > 0f) {
            // Behind the words, so they stay as sharp as before.
            val from = if (at.isSpecified) at else center
            drawRect(color, alpha = .05f * strength.value)
            drawCircle(
                Brush.radialGradient(0f to warm, .45f to warm.copy(alpha = .4f), 1f to warm.copy(alpha = 0f), center = from, radius = 95.dp.toPx()),
                95.dp.toPx(), from, alpha = (if (color.luminance() > .5f) .34f else .6f) * strength.value,
            )
        }
        drawContent()
    }
}

/** The body of every button: a soft block, blue for the one main action. */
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
    leading: ImageVector? = null,
    enabled: Boolean = true,
) {
    // A main action that cannot be used yet goes quiet, with words still dark enough to read.
    val waiting = main && !enabled
    val fill = if (waiting) lumus.soft else fill
    val ink = if (waiting) lumus.ink2 else ink
    val touch = remember { MutableInteractionSource() }
    val ground = remember(ink) { Press(ink) }
    Box(
        modifier.alpha(if (enabled || main) 1f else .6f).heightIn(min = maxOf(height, 48.dp)).pressScale(touch, .97f)
            .clickable(touch, null, enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.matchParentSize().padding(vertical = ((48.dp - height) / 2).coerceAtLeast(0.dp))
                .clip(RoundedCornerShape(if (height < 50.dp) 14.dp else 18.dp)).background(fill)
                .indication(touch, ground),
        )
        Row(Modifier.padding(horizontal = side, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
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

/** A statement to agree to. Round circles are kept for work to hand in. */
@Composable
fun TickBox(on: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val edge = lumus.ink2
    val fill = lumus.blue
    val shape = RoundedCornerShape(7.dp)
    Box(
        modifier.size(22.dp).alpha(if (enabled) 1f else .6f)
            .then(if (on) Modifier.background(fill, shape) else Modifier.border(1.8.dp, edge, shape)),
        contentAlignment = Alignment.Center,
    ) {
        if (on) Icon(icon("tick", width = 3f), null, Modifier.size(14.dp), tint = lumus.onBlue)
    }
}

/** Work going on: a light runs along its thread; with [progress] it pulls a blue thread behind it. */
@Composable
fun WorkBar(modifier: Modifier = Modifier, progress: Float? = null) {
    val run = if (progress != null || LocalReducedMotion.current) null else rememberInfiniteTransition(label = "work")
        .animateFloat(0f, PaceTurn, infiniteRepeatable(tween((PaceTurn * 1000).toInt(), easing = LinearEasing)), label = "run")
    val reached by animateFloatAsState((progress ?: 0f).coerceIn(0f, 1f), calm(LocalReducedMotion.current, spring(1f, 200f)), label = "reached")
    val ink = threads
    val blue = lumus.blue
    Canvas(modifier.height(22.dp).then(if (progress == null) Modifier.progressSemantics() else Modifier.progressSemantics(progress))) {
        val r = 6.5.dp.toPx()
        val y = size.height / 2
        drawLine(ink.thread, Offset(r, y), Offset(size.width - r, y), 2.4.dp.toPx(), StrokeCap.Round)
        if (progress != null) {
            val x = r + (size.width - 2 * r) * reached
            drawLine(blue, Offset(r, y), Offset(x, y), 3.2.dp.toPx(), StrokeCap.Round)
            bead(Offset(x, y), r, 1f, ink)
        } else running(run?.value, y, r, ink)
    }
}

/** The light running between the ends of a thread; without [time] it waits in the middle. */
private fun DrawScope.running(time: Float?, y: Float, r: Float, ink: ThreadInk) {
    val half = (size.width / 2 - r * 1.4f).coerceAtLeast(0f)
    val x = center.x + half * pace(time ?: 0f)
    if (time != null) trail(Offset(x - (pace(time + .1f) - pace(time - .1f)) * half * .5f, y), Offset(x, y), r * .7f, ink)
    bead(Offset(x, y), r, 1f, ink)
}

/** Pull to refresh: the page comes down on a thread, and the light on it lights up once it is far enough. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Refreshable(isRefreshing: Boolean, onRefresh: () -> Unit, modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    val state = rememberPullToRefreshState()
    val reduced = LocalReducedMotion.current
    val busy by animateFloatAsState(if (isRefreshing) 1f else 0f, calm(reduced, tween(220)), label = "busy")
    val ink = threads
    PullToRefreshBox(isRefreshing, onRefresh, modifier, state, indicator = {
        if (isRefreshing || busy > 0f || state.distanceFraction > 0f) {
            val time = if (!isRefreshing || reduced) null else rememberInfiniteTransition(label = "refresh")
                .animateFloat(0f, PaceTurn, infiniteRepeatable(tween((PaceTurn * 1000).toInt(), easing = LinearEasing)), label = "run")
            Canvas(
                Modifier.align(Alignment.TopCenter).widthIn(max = 640.dp).fillMaxWidth().padding(horizontal = 24.dp).height(16.dp)
                    .graphicsLayer { alpha = maxOf(busy, state.distanceFraction * 2).coerceIn(0f, 1f) }
                    .then(if (isRefreshing) Modifier.progressSemantics() else Modifier),
            ) {
                val pulled = state.distanceFraction.coerceIn(0f, 1.6f) * (1 - busy)
                val y = 8.dp.toPx()
                val low = y + bend(pulled * 34, 40f).dp.toPx()
                val x = center.x
                if (time != null) {
                    drawLine(ink.thread, Offset(0f, y), Offset(size.width, y), 2.2.dp.toPx(), StrokeCap.Round)
                    running(time.value, y, 7.5.dp.toPx(), ink)
                } else {
                    thread(Offset(0f, y), Offset(x, low), Offset(size.width, y), ink.thread, 2.2.dp.toPx())
                    bead(
                        Offset(x, low), (6 + 3 * pulled.coerceAtMost(1f)).dp.toPx(), maxOf(pulled.coerceAtMost(1f), busy), ink,
                        if (pulled >= 1f && !isRefreshing) 1f else 0f, Face.Big,
                    )
                }
            }
        }
    }) {
        val page = this
        Box(Modifier.graphicsLayer {
            translationY = (bend(state.distanceFraction * 44, 60f) * (1 - busy) + 16 * busy).dp.toPx()
        }) { page.content() }
    }
}

/** A page that comes up from the bottom edge. */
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
    dragHandle = { SheetThread(state) },
    content = content,
)

/** The handle of a sheet: a short thread that gives way while the sheet is pulled down. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SheetThread(state: SheetState) {
    val ink = threads
    // Where it rests once it is open.
    val top = remember { floatArrayOf(Float.MAX_VALUE) }
    Canvas(Modifier.size(64.dp, 34.dp)) {
        val at = runCatching { state.requireOffset() }.getOrDefault(0f)
        top[0] = minOf(top[0], at)
        val sag = bend((at - top[0]).toDp().value * .5f, 12f)
        val low = Offset(center.x, 15.dp.toPx() + sag.dp.toPx())
        val half = 20.dp.toPx()
        thread(Offset(center.x - half, 15.dp.toPx()), low, Offset(center.x + half, 15.dp.toPx()), ink.edge, 3.4.dp.toPx())
        if (sag > 1f) bead(low, 6.dp.toPx(), (sag / 4).coerceAtMost(1f), ink)
    }
}

/** The word after something that can be taken back: the thread gets shorter until the chance is over. */
@Composable
fun LumusSnack(data: SnackbarData) {
    val action = data.visuals.actionLabel
    val panel = if (lumus.dark) lumus.nang else Color(0xFF1B2230)
    val words = Color(0xFFF0F3F8)
    val shape = RoundedCornerShape(16.dp)
    val time = when (data.visuals.duration) {
        SnackbarDuration.Short -> 4000L
        SnackbarDuration.Long -> 10_000L
        SnackbarDuration.Indefinite -> Long.MAX_VALUE
    }
    val given = LocalAccessibilityManager.current?.calculateRecommendedTimeoutMillis(time, containsIcons = true, containsText = true, containsControls = action != null) ?: time
    val left = remember(data) { Animatable(1f) }
    LaunchedEffect(data) { if (action != null && given < 120_000) left.animateTo(0f, tween(given.toInt(), easing = LinearEasing)) }
    Row(
        Modifier.padding(horizontal = 14.dp, vertical = 10.dp).widthIn(max = 560.dp).fillMaxWidth().clip(shape).background(panel)
            .drawBehind {
                if (action == null || given >= 120_000) return@drawBehind
                val side = 16.dp.toPx()
                val y = size.height - 7.dp.toPx()
                val x = side + (size.width - 2 * side) * left.value
                drawLine(Color(0xFF465069), Offset(side, y), Offset(size.width - side, y), 2.dp.toPx(), StrokeCap.Round)
                drawLine(Color(0xFFFFD45C), Offset(side, y), Offset(x, y), 2.4.dp.toPx(), StrokeCap.Round)
                bead(Offset(x, y), 5.dp.toPx(), 1f, night)
            }
            .heightIn(min = 52.dp).padding(start = 16.dp, end = if (action == null) 16.dp else 4.dp, bottom = if (action == null) 0.dp else 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(data.visuals.message, Modifier.weight(1f).padding(vertical = 10.dp), color = words, style = MaterialTheme.typography.bodyMedium)
        if (action != null) CompositionLocalProvider(LocalContentColor provides words) {
            Box(
                Modifier.clip(RoundedCornerShape(12.dp)).clickable(role = Role.Button) { data.performAction() }.heightIn(min = 48.dp).padding(horizontal = 12.dp),
                contentAlignment = Alignment.Center,
            ) { Text(action, color = Color(0xFF9DB8FF), style = MaterialTheme.typography.labelLarge) }
        }
    }
}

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
