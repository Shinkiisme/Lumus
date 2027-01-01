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
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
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
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import kotlin.math.exp
import kotlin.math.max
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

// Lumus's own controls: soft blocks with round corners. Blue is what is on or where you are, and a
// touch makes the block a little darker and lets it sink. Slanted lines are kept for courses.

/**
 * The answer to a touch, in place of Android's ripple: the ground gets a little darker.
 * [ink] is for grounds whose text colour is not known where the touch is handled.
 */
data class Press(val ink: Color? = null) : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode = PressNode(interactionSource, ink)
}

private class PressNode(private val source: InteractionSource, private val ink: Color?) :
    Modifier.Node(), DrawModifierNode, CompositionLocalConsumerModifierNode {
    private val strength = Animatable(0f)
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
                        shown = launch { strength.animateTo(1f, tween(70)) }
                    }
                    // A quick tap is still seen before it goes.
                    is PressInteraction.Release, is PressInteraction.Cancel -> {
                        val before = shown
                        fade = launch {
                            before?.join()
                            strength.animateTo(0f, tween(220))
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
        if (strength.value > 0f) drawRect(color, alpha = (if (ink == null) .08f else .14f) * strength.value)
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

/** The switch: its block stretches over to the other side. Without [onChange] the row around it is the control. */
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
            val inset = 4.dp.toPx()
            val thumb = Size(22.dp.toPx() + 10.dp.toPx() * 4 * share * (1 - share), size.height - 2 * inset)
            val x = inset + (size.width - thumb.width - 2 * inset) * at
            drawRoundRect(bar, Offset(x, inset), thumb, CornerRadius(7.5.dp.toPx()))
        }
    }
}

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

/** One of several things that can each be on. */
@Composable
fun BlockChip(text: String, on: Boolean, onClick: () -> Unit) {
    val ground by animateFloatAsState(if (on) 1f else 0f, tween(fadeDuration(Motion.FastMs, LocalReducedMotion.current)), label = "chip")
    val ink = if (on) lumus.onBlue else lumus.ink
    val touch = remember { MutableInteractionSource() }
    Box(
        Modifier.pressScale(touch, .96f).toggleable(on, touch, null, role = Role.Checkbox) { onClick() }.heightIn(min = 48.dp),
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.matchParentSize().padding(vertical = 5.dp).clip(RoundedCornerShape(12.dp)).background(lerp(lumus.soft, lumus.blue, ground))
            .indication(touch, remember(ink) { Press(ink) }))
        Text(text, Modifier.padding(horizontal = 16.dp, vertical = 8.dp), style = MaterialTheme.typography.labelLarge, color = ink)
    }
}

/** Work going on: a round bar filling up; without [progress] a piece of blue runs along it. */
@Composable
fun WorkBar(modifier: Modifier = Modifier, progress: Float? = null) {
    val run = if (progress != null || LocalReducedMotion.current) null else rememberInfiniteTransition(label = "work")
        .animateFloat(-.35f, 1f, infiniteRepeatable(tween(1200, easing = LinearEasing)), label = "run")
    val off = if (lumus.dark) lumus.nang else lumus.line
    val blue = lumus.blue
    Canvas(
        modifier.height(12.dp).padding(vertical = 3.dp).clip(RoundedCornerShape(3.dp)).background(off)
            .then(if (progress == null) Modifier.progressSemantics() else Modifier.progressSemantics(progress)),
    ) {
        val from = if (progress != null) 0f else run?.value ?: .3f
        val width = (progress ?: .35f).coerceIn(0f, 1f) * size.width
        if (width > 0f) drawRoundRect(blue, Offset(from * size.width, 0f), Size(width, size.height), CornerRadius(size.height / 2))
    }
}

/** 1 at 0, falling away on both sides. */
private fun bump(away: Float) = exp(-away * away * 60)

/** Pull to refresh: three dots fill up as the page comes down. */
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
                    .padding(horizontal = 13.dp, vertical = 11.dp).size(30.dp, 8.dp).then(if (isRefreshing) Modifier.progressSemantics() else Modifier),
            ) {
                for (i in 0..2) {
                    val share = i / 2f
                    val color = lerp(off, blue, if (wave != null) bump((share - wave.value) * .5f)
                    else (state.distanceFraction * 3 - share * 2).coerceIn(0f, 1f))
                    drawCircle(color, size.height / 2, Offset(size.height / 2 + share * (size.width - size.height), size.height / 2))
                }
            }
        }
    }, content = content)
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
    dragHandle = { Box(Modifier.padding(top = 12.dp, bottom = 14.dp).size(36.dp, 5.dp).background(lumus.ink3, RoundedCornerShape(3.dp))) },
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
