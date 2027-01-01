package io.lumus.android

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.AnimationVector1D
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitVerticalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.verticalDrag
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.sin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

// What Lumus's controls are made of: a thread, and a light with a blue cap that rests or slides on
// it. Yellow is on, grey is off. A light wakes up and shows a face only when it is touched, so Đóm
// stays the only one that is always looking.

internal class ThreadInk(
    val thread: Color, val off: Color, val cap: Color, val edge: Color, val lit: Color,
    /** How strongly a light shines on this ground. */
    val glow: Float,
)
private val day = ThreadInk(Color(0xFFC6CCD6), Color(0xFFE3E7EE), Color(0xFFAAB2BF), Color(0xFF8C95A3), Color(0xFFFFBE2E), .6f)
internal val night = ThreadInk(Color(0xFF3F4859), Color(0xFF4A5468), Color(0xFF8B95A6), Color(0xFF7A8392), Color(0xFFFFD45C), .8f)
internal val threads: ThreadInk
    @Composable @ReadOnlyComposable get() = if (lumus.dark) night else day

internal enum class Face { Open, Big, Shut }

private val capBlue = Color(0xFF3F73F0)
private val faceInk = Color(0xFF1B2238)
private val shine = Color(0xFFF6EC55)
// The light is drawn one unit round the origin and scaled.
private val cap by lazy { PathParser().parsePathString("M-.945-.333A1 1 0 0 1 .945-.333Q0-.593-.945-.333Z").toPath() }
private val halo = Brush.radialGradient(
    0f to shine.copy(alpha = .85f), .5f to shine.copy(alpha = .3f), 1f to shine.copy(alpha = 0f), center = Offset.Zero, radius = 2.3f,
)
private val lids by lazy { PathParser().parsePathString("M-.62-.05q.143.1.286 0M.33-.03q.143.1.286 0").toPath() }

/** A light of radius [r] px. [lit] and [wake] go from 0 to 1, [tall] over 1 stretches it upwards. */
internal fun DrawScope.bead(at: Offset, r: Float, lit: Float, ink: ThreadInk, wake: Float = 0f, face: Face = Face.Open, tall: Float = 1f) {
    val on = lit.coerceIn(0f, 1f)
    withTransform({ translate(at.x, at.y); scale(r, r, Offset.Zero) }) {
        if (on > .02f) drawCircle(halo, 2.3f, Offset.Zero, alpha = ink.glow * on)
    }
    withTransform({ translate(at.x, at.y); scale(r / kotlin.math.sqrt(tall), r * tall, Offset.Zero) }) {
        if (on < 1f) {
            drawCircle(ink.off, 1f, Offset.Zero)
            drawCircle(ink.edge, 1f, Offset.Zero, alpha = 1 - on, style = Stroke(1.4.dp.toPx() / r))
            drawPath(cap, ink.cap)
        }
        drawCircle(ink.lit, 1f, Offset.Zero, alpha = on)
        drawPath(cap, capBlue, alpha = on)
        if (wake > .02f) {
            val eyes = wake.coerceAtMost(1f)
            if (face == Face.Shut) drawPath(lids, faceInk, eyes, Stroke(.1f, cap = StrokeCap.Round))
            else for (x in listOf(-.476f, .476f)) {
                drawCircle(faceInk, if (face == Face.Big) .17f else .12f, Offset(x, -.03f), eyes)
                if (face == Face.Big) drawCircle(Color.White, .055f, Offset(x + .057f, -.09f), eyes)
            }
            if (face == Face.Big) drawCircle(faceInk, .13f, Offset(0f, .29f), eyes)
            else drawLine(faceInk, Offset(-.12f, .22f), Offset(.12f, .22f), .095f, StrokeCap.Round, alpha = eyes)
        }
    }
}

/** The light a moving bead leaves behind, from [back] to where it is. */
internal fun DrawScope.trail(back: Offset, at: Offset, width: Float, ink: ThreadInk) {
    if ((at - back).getDistance() < 2f) return
    drawLine(Brush.linearGradient(listOf(ink.lit.copy(alpha = 0f), ink.lit), back, at), back, at, width, StrokeCap.Round)
}

/** A thread from [a] to [b] that hangs down to pass through [low]. */
internal fun DrawScope.thread(a: Offset, low: Offset, b: Offset, color: Color, width: Float) {
    val path = Path()
    path.moveTo(a.x, a.y)
    path.cubicTo((a.x + low.x) / 2, a.y, (a.x + low.x) / 2, low.y, low.x, low.y)
    path.cubicTo((b.x + low.x) / 2, low.y, (b.x + low.x) / 2, b.y, b.x, b.y)
    drawPath(path, color, style = Stroke(width, cap = StrokeCap.Round))
}

internal fun <T> calm(reduced: Boolean, spec: AnimationSpec<T>): AnimationSpec<T> = if (reduced) snap() else spec

/** How far [pull] bends a thread: less and less, never past [most]. */
internal fun bend(pull: Float, most: Float) = most * (1 - exp(-pull.coerceAtLeast(0f) / most))

/** The eyes open at once and stay a moment after the touch. */
private suspend fun Animatable<Float, AnimationVector1D>.blinkAwake() {
    animateTo(1f, tween(90))
    delay(650)
    animateTo(0f, tween(220))
}

/**
 * The switch: a light that slides along its thread. The whole row around it is the control, and gives
 * its [touch] so the thread gives way under the finger.
 */
@Composable
fun Lever(on: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true, touch: InteractionSource? = null) {
    val reduced = LocalReducedMotion.current
    val at = remember { Animatable(if (on) 1f else 0f) }
    val sag = remember { Animatable(0f) }
    val wake = remember { Animatable(0f) }
    val none = remember { MutableInteractionSource() }
    val held by (touch ?: none).collectIsPressedAsState()
    LaunchedEffect(on, reduced) {
        val to = if (on) 1f else 0f
        if (at.targetValue == to) return@LaunchedEffect
        launch { at.animateTo(to, calm(reduced, spring(.6f, 260f))) }
        if (!reduced) wake.blinkAwake()
    }
    LaunchedEffect(held, reduced) { if (!reduced) sag.animateTo(if (held) 5f else 0f, spring(.3f, 700f)) }
    val ink = threads
    val blue = lumus.blue
    Canvas(modifier.alpha(if (enabled) 1f else .6f).size(58.dp, 34.dp)) {
        val y = size.height / 2
        val side = 4.dp.toPx()
        val x = 11.dp.toPx() + (size.width - 23.dp.toPx()) * at.value
        val low = y + sag.value.dp.toPx()
        val share = at.value.coerceIn(0f, 1f)
        thread(Offset(side, y), Offset(x, low), Offset(size.width - side, y), ink.edge, 2.8.dp.toPx())
        if (share > .01f) thread(Offset(side, y), Offset(x, low), Offset(x, low), blue.copy(alpha = share), 3.4.dp.toPx())
        trail(Offset(x - (at.velocity * 3).coerceIn(-24f, 24f).dp.toPx(), low), Offset(x, low), 5.dp.toPx(), ink)
        bead(
            Offset(x, low), 10.5.dp.toPx(), share, ink, maxOf(wake.value, if (held) .99f else 0f),
            if (held) Face.Big else if (on) Face.Open else Face.Shut, 1 - (abs(at.velocity) * .03f).coerceAtMost(.2f),
        )
    }
}

/** One of several answers: lit when it is the one. */
@Composable
fun LightDot(on: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val lit by animateFloatAsState(
        if (on) 1f else 0f, calm(LocalReducedMotion.current, spring(.5f, 420f)), label = "dot",
    )
    val ink = threads
    Canvas(modifier.size(22.dp).alpha(if (enabled) 1f else .6f)) { bead(center, (7.5f + 1.5f * lit).dp.toPx(), lit, ink) }
}

/**
 * Lights on one thread that are switched one by one, or with [single] only one at a time. [end] names
 * what the thread leads to.
 */
@Composable
fun Beads(labels: List<String>, on: (Int) -> Boolean, end: String? = null, single: Boolean = false, pick: (Int) -> Unit) {
    val ink = threads
    val ring = lumus.ink
    CappedFontScale(1.5f) {
        Row(Modifier.fillMaxWidth().then(if (single) Modifier.selectableGroup() else Modifier)) {
            labels.forEachIndexed { i, label ->
                val lit = on(i)
                val touch = remember { MutableInteractionSource() }
                val tap = if (single) Modifier.selectable(lit, touch, LocalIndication.current, role = Role.RadioButton) { pick(i) }
                else Modifier.toggleable(lit, touch, LocalIndication.current, role = Role.Checkbox) { pick(i) }
                Column(Modifier.weight(1f).clip(RoundedCornerShape(14.dp)).then(tap).heightIn(min = 64.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Bead(lit, touch, ink, first = i == 0, last = end == null && i == labels.lastIndex)
                    BeadName(label, lit)
                }
            }
            if (end != null) Column(Modifier.weight(.8f), horizontalAlignment = Alignment.CenterHorizontally) {
                Canvas(Modifier.fillMaxWidth().height(42.dp)) {
                    val r = 10.dp.toPx()
                    drawLine(ink.thread, Offset(0f, center.y), Offset(center.x - r, center.y), 2.4.dp.toPx())
                    drawCircle(ring, r, center, style = Stroke(2.dp.toPx()))
                }
                BeadName(end, true)
            }
        }
    }
}

@Composable
private fun BeadName(text: String, strong: Boolean) = Text(
    text, Modifier.padding(start = 2.dp, end = 2.dp, bottom = 4.dp), color = if (strong) lumus.ink else lumus.ink2, textAlign = TextAlign.Center,
    style = lumusStyle(13.5f, 1.35f, -.008f, if (strong) FontWeight.SemiBold else FontWeight.Medium),
)

@Composable
private fun Bead(on: Boolean, touch: InteractionSource, ink: ThreadInk, first: Boolean, last: Boolean) {
    val reduced = LocalReducedMotion.current
    val lit = remember { Animatable(if (on) 1f else 0f) }
    val sag = remember { Animatable(0f) }
    val wake = remember { Animatable(0f) }
    val held by touch.collectIsPressedAsState()
    LaunchedEffect(on, reduced) {
        val to = if (on) 1f else 0f
        if (lit.targetValue == to) return@LaunchedEffect
        launch { lit.animateTo(to, calm(reduced, spring(.45f, 300f))) }
        if (on && !reduced) wake.blinkAwake() else wake.snapTo(0f)
    }
    LaunchedEffect(held, reduced) { if (!reduced) sag.animateTo(if (held) 6f else 0f, spring(.24f, 600f)) }
    Canvas(Modifier.fillMaxWidth().height(42.dp)) {
        val low = center.copy(y = center.y + sag.value.dp.toPx())
        val out = 22.dp.toPx()
        thread(
            Offset(if (first) (center.x - out).coerceAtLeast(0f) else 0f, center.y), low,
            Offset(if (last) (center.x + out).coerceAtMost(size.width) else size.width, center.y), ink.thread, 2.4.dp.toPx(),
        )
        bead(low, (8 + 2.5f * lit.value).dp.toPx(), lit.value, ink, wake.value)
    }
}

/**
 * Steps down a thread, one of them lit. The light can also be dragged; nothing is lit while [chosen]
 * is null. Only the chosen step says what it covers.
 */
@Composable
fun LightSteps(steps: List<String>, chosen: Int?, note: (Int) -> String?, pick: (Int) -> Unit) {
    val reduced = LocalReducedMotion.current
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    val centres = remember(steps.size) { mutableStateListOf(*Array(steps.size) { 0f }) }
    val at = remember { Animatable(-1f) }
    val wake = remember { Animatable(0f) }
    var dragged by remember { mutableStateOf(false) }
    val spot = chosen?.let { centres[it] } ?: 0f
    LaunchedEffect(spot, dragged, reduced) {
        if (dragged || spot == 0f) return@LaunchedEffect
        if (at.value < 0f) at.snapTo(spot) else at.animateTo(spot, calm(reduced, spring(.62f, 240f)))
    }
    val now by rememberUpdatedState(chosen)
    val choose by rememberUpdatedState(pick)
    val ink = threads
    Column(
        Modifier.fillMaxWidth().selectableGroup()
            .pointerInput(steps.size) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    if (down.position.x > 48.dp.toPx() || now == null) return@awaitEachGesture
                    val start = awaitVerticalTouchSlopOrCancellation(down.id) { change, _ -> change.consume() } ?: return@awaitEachGesture
                    dragged = true
                    fun nearest(y: Float) = centres.indices.minBy { abs(centres[it] - y) }
                    var y = start.position.y
                    var near = nearest(y)
                    scope.launch { wake.animateTo(1f, tween(90)) }
                    try {
                        verticalDrag(start.id) {
                            it.consume()
                            y = (y + it.positionChange().y).coerceIn(centres.first() - 12.dp.toPx(), centres.last() + 12.dp.toPx())
                            scope.launch { at.snapTo(y) }
                            if (nearest(y) != near) { near = nearest(y); performLightHaptic(view) }
                        }
                    } finally {
                        dragged = false
                        scope.launch { wake.animateTo(0f, tween(400)) }
                        if (near != now) choose(near)
                    }
                }
            }
            .drawWithContent {
                val x = 20.dp.toPx()
                val out = 14.dp.toPx()
                if (centres.last() > 0f) {
                    drawLine(ink.thread, Offset(x, centres.first() - out), Offset(x, centres.last() + out), 2.4.dp.toPx(), StrokeCap.Round)
                    for (y in centres) drawCircle(ink.thread, 4.5.dp.toPx(), Offset(x, y))
                }
                if (chosen != null && at.value >= 0f) {
                    val rush = (at.velocity * .05f).coerceIn(-44.dp.toPx(), 44.dp.toPx())
                    trail(Offset(x, at.value - rush), Offset(x, at.value), 5.dp.toPx(), ink)
                    bead(Offset(x, at.value), 11.dp.toPx(), 1f, ink, wake.value, Face.Big, 1 + (abs(rush) / 220.dp.toPx()).coerceAtMost(.25f))
                }
                drawContent()
            },
    ) {
        steps.forEachIndexed { i, step ->
            val on = i == chosen
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).selectable(on, role = Role.RadioButton) { pick(i) }
                    .onPlaced { centres[i] = it.positionInParent().y + it.size.height / 2f }
                    .heightIn(min = 50.dp).padding(start = 48.dp, end = 8.dp, top = 5.dp, bottom = 5.dp),
                verticalArrangement = Arrangement.Center,
            ) {
                Text(step, style = lumusStyle(16f, 1.4f, -.014f, if (on) FontWeight.SemiBold else FontWeight.Medium), color = if (on) lumus.blue else lumus.ink)
                note(i)?.let { Muted(it, small = true) }
            }
        }
    }
}

/**
 * A thread along the bottom of a row of [count] equal cells, hanging down under the one at [index] where
 * the light is. The [knots] are cells with something in them.
 */
internal fun Modifier.lightUnder(index: Int, count: Int, drag: Float? = null, knots: (Int) -> Boolean = { false }): Modifier = composed {
    val reduced = LocalReducedMotion.current
    val at = remember { Animatable(index.coerceAtLeast(0).toFloat()) }
    val down = remember { Animatable(if (index >= 0) 1f else 0f) }
    val on = index >= 0 || drag != null
    LaunchedEffect(index, drag, reduced) {
        val to = drag ?: index.toFloat()
        // From nowhere it comes down where it is wanted instead of flying in.
        if (on && down.targetValue == 0f) at.snapTo(to)
        launch { down.animateTo(if (on) 1f else 0f, calm(reduced, spring(.6f, 300f))) }
        if (on) at.animateTo(to, calm(reduced, spring(.64f, if (drag != null) 900f else 260f)))
    }
    val ink = threads
    drawWithContent {
        drawContent()
        val cell = size.width / count
        val y = size.height - 12.dp.toPx()
        val x = (at.value + .5f) * cell
        val low = Offset(x, y + (if (drag != null) 9 else 5).dp.toPx() * down.value)
        val wide = 34.dp.toPx()
        val start = 6.dp.toPx()
        drawLine(ink.thread, Offset(start, y), Offset((x - wide).coerceAtLeast(start), y), 2.dp.toPx(), StrokeCap.Round)
        drawLine(ink.thread, Offset((x + wide).coerceAtMost(size.width - start), y), Offset(size.width - start, y), 2.dp.toPx(), StrokeCap.Round)
        thread(Offset((x - wide).coerceAtLeast(start), y), low, Offset((x + wide).coerceAtMost(size.width - start), y), ink.thread, 2.dp.toPx())
        for (i in 0 until count) if (knots(i) && abs(at.value - i) > .35f) drawCircle(ink.edge, 3.dp.toPx(), Offset((i + .5f) * cell, y))
        if (down.value > .02f) {
            val lit = down.value.coerceIn(0f, 1f)
            trail(Offset(x - (at.velocity * 5).coerceIn(-34f, 34f).dp.toPx(), low.y - 1.dp.toPx()), low.copy(y = low.y - 1.dp.toPx()), 4.dp.toPx(), ink)
            bead(low.copy(y = low.y - 1.dp.toPx()), 6.dp.toPx() * lit, 1f, ink)
        }
    }
}

/** The blue thread that is pulled along the bottom of a field while it is typed in. */
internal fun Modifier.typeThread(focused: Boolean, color: Color? = null): Modifier = composed {
    val reach = remember { Animatable(if (focused) 1f else 0f) }
    val reduced = LocalReducedMotion.current
    LaunchedEffect(focused, reduced) { reach.animateTo(if (focused) 1f else 0f, calm(reduced, tween(if (focused) 320 else 160, easing = Motion.StandardEasing))) }
    val ink = threads
    val blue = color ?: lumus.blue
    drawWithContent {
        drawContent()
        val side = 16.dp.toPx()
        val y = size.height - 5.dp.toPx()
        val x = side + (size.width - 2 * side) * reach.value
        if (reach.value > .01f) {
            drawLine(blue, Offset(side, y), Offset(x, y), 2.2.dp.toPx(), StrokeCap.Round)
            if (reach.value < .985f && focused) bead(Offset(x, y), 4.5.dp.toPx(), 1f, ink)
        }
    }
}

/** Where a light is at [time] seconds as it runs back and forth, from -1 to 1. */
internal fun pace(time: Float) = sin(time * 4.4f)
internal const val PaceTurn = (2 * PI / 4.4).toFloat()

/** The blue thread under a chosen number, where a whole row has no room for a light. */
@Composable
internal fun Modifier.underThread(on: Boolean): Modifier {
    val reach by animateFloatAsState(
        if (on) 1f else 0f, calm(LocalReducedMotion.current, spring(.55f, 420f)), label = "under",
    )
    val blue = lumus.blue
    return drawWithContent {
        drawContent()
        val y = size.height - 2.dp.toPx()
        val half = 11.dp.toPx() * reach
        if (half > 1f) thread(Offset(center.x - half, y), center.copy(y = y + 2.dp.toPx()), Offset(center.x + half, y), blue, 3.dp.toPx())
    }
}
