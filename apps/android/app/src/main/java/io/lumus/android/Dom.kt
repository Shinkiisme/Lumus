package io.lumus.android

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.changedToDownIgnoreConsumed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.ZoneId
import kotlin.math.hypot
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import uniffi.lumus_core.DomEngine
import uniffi.lumus_core.DomFrame
import uniffi.lumus_core.DomMood
import uniffi.lumus_core.DomPart
import uniffi.lumus_core.DomPlace
import uniffi.lumus_core.DomPoint
import uniffi.lumus_core.domShapes

// Đóm, the firefly. The shared engine decides what it does; this file tells it what is on screen,
// draws it over the pages and hands it the finger.

/** The circle a finger just ticked: where it was and its colours. */
data class Snack(val key: String, val at: Offset, val fill: Color, val ring: Color, val time: Double, val undo: Boolean)

internal fun seconds() = System.nanoTime() / 1e9
private fun Offset.point() = DomPoint(x, y)

/** What the pages report about themselves, in dp of the window. */
class DomStage(seed: UInt, on: Boolean) {
    internal val engine = DomEngine(seed, on)
    // Newest last: while one tab slides over another, the new one counts.
    private val lines = LinkedHashMap<Any, Pair<Rect, Float>>()
    private val gaps = LinkedHashMap<Any, Rect>()
    private val blocks = LinkedHashMap<Any, Rect>()
    // Where the thread of the bottom bar hangs down.
    private val dips = LinkedHashMap<Any, Offset>()
    private val floors = LinkedHashMap<Any, Rect>()
    internal val floor get() = floors.values.lastOrNull()?.top?.coerceAtMost(size.second) ?: size.second
    internal var size = 0f to 0f
    internal var page = 0
    internal var mood = DomMood.DAY
    internal var dark = false
    internal var shown = false
    internal var snack: Snack? = null
    internal val wake = Channel<Unit>(Channel.CONFLATED)
    private var dirty = true
    internal var frame: DomFrame? = null
        private set
    /** Changes whenever there is something new to draw. */
    internal var version by mutableIntStateOf(0)
        private set
    /** It sits on the thread of the bottom bar, in the place of the light there. */
    internal var riding by mutableStateOf(false)
        private set
    /** How far the marker's line hangs down in dp, and where as a share of its length. */
    var bend by mutableStateOf(0f to 0f)
        private set

    private fun <T : Any> put(map: LinkedHashMap<Any, T>, key: Any, value: T?) {
        if (map[key] == value) return
        if (value == null) map.remove(key) else map[key] = value
        changed()
    }
    fun line(key: Any, bounds: Rect?, progress: Float) = put(lines, key, bounds?.let { it to progress })
    fun gap(key: Any, bounds: Rect?) = put(gaps, key, bounds)
    fun block(key: Any, bounds: Rect?) = put(blocks, key, bounds)
    fun floor(key: Any, bounds: Rect?) = put(floors, key, bounds)
    fun dip(key: Any, at: Offset?) = put(dips, key, at)

    internal fun changed() {
        dirty = true
        version++
        wake.trySend(Unit)
    }

    /** Moves it to [now]. Pages that moved since the last frame are looked at first. */
    internal fun step(now: Double): DomFrame {
        if (dirty) {
            dirty = false
            val header = gaps.values.lastOrNull()
            val line = lines.values.lastOrNull { (l, _) ->
                l.width >= 66 && l.top >= maxOf(90f, (header?.bottom ?: 0f) + 24f) && l.top < floor
            }
            val gap = header?.takeIf { it.width >= 66 && it.height >= 42 && it.bottom >= 64 && it.bottom < floor }
            val dip = dips.values.lastOrNull()
            val home = when {
                line != null -> line.let { (l, at) -> DomPoint((l.left + l.width * at).coerceIn(l.left + 30, l.right - 30), l.center.y) }
                dip != null -> dip.point()
                gap != null -> DomPoint(gap.center.x, gap.bottom)
                else -> null
            }
            engine.onThread(line == null && dip != null)
            engine.scene(
                now, (page.toUInt().toULong() * 2u) + (if (line != null) 1u else 0u) + 1u,
                size.first, floor, home, line?.first?.let { DomPlace(it.left, it.right, it.center.y) }, mood,
                blocks.values.filter { it.top > 80 && it.top < floor }.map { DomPlace(it.left, it.right, it.top) },
            )
        }
        return engine.frame(now, dark).also {
            frame = it
            bend = it.bend to it.bendAt
            riding = it.riding && it.visible
        }
    }

    /** The frame to draw; blocks that a scroll just moved take it along in the same frame. */
    internal fun current(): DomFrame? {
        version
        return if (dirty && size.first > 0) step(seconds()) else frame
    }

    internal suspend fun run() {
        while (true) {
            val wait = withFrameNanos {
                if (size.first <= 0f) null else step(it / 1e9).wait.also { version++ }
            }
            if (wait == 0f) continue
            if (wait == null) wake.receive() else withTimeoutOrNull((wait * 1000).toLong()) { wake.receive() }
        }
    }
}

val LocalDom = staticCompositionLocalOf<DomStage?> { null }

@Composable
private fun Modifier.domPlace(report: DomStage.(Any, Rect?) -> Unit): Modifier {
    val stage = LocalDom.current ?: return this
    val density = LocalDensity.current
    val key = remember { Any() }
    DisposableEffect(stage) { onDispose { stage.report(key, null) } }
    return onGloballyPositioned {
        val bounds = it.boundsInRoot().dp(density)
        stage.report(key, bounds.takeUnless { b -> b.isEmpty })
    }
}

@Composable internal fun Modifier.domPerch() = domPlace { key, rect -> block(key, rect) }
@Composable internal fun Modifier.domGap() = domPlace { key, rect -> gap(key, rect) }
@Composable internal fun Modifier.domLine(progress: Float) = domPlace { key, rect -> line(key, rect, progress) }
@Composable internal fun Modifier.domFloor() = domPlace { key, rect -> floor(key, rect) }

internal fun Rect.dp(density: Density) = Rect(left / density.density, top / density.density, right / density.density, bottom / density.density)

private class Shape(val part: DomPart, val path: Path, val color: Color, val stroke: Stroke?)

private fun rgb(color: UInt, alpha: Float = 1f) = Color(0xFF000000.toInt() or color.toInt()).copy(alpha = alpha)

private val shapes by lazy {
    domShapes().map { s ->
        Shape(
            s.part, PathParser().parsePathString(s.path).toPath(), rgb(s.color, s.alpha),
            if (s.stroke > 0) Stroke(s.stroke, cap = StrokeCap.Round) else null,
        )
    }
}
private val bodyPaint = Brush.verticalGradient(0.36f to Color(0xFFFFCF4A), 1f to Color(0xFFFBF37A), startY = 24f, endY = 106f)
private val glowPaint = Color(0xFFF6EC55).let {
    Brush.radialGradient(0f to it.copy(alpha = 0.8f), 0.55f to it.copy(alpha = 0.3f), 1f to it.copy(alpha = 0f), center = Offset(60f, 90f), radius = 66f)
}

/** The drawing, in dp: the scope is already scaled. */
private fun DrawScope.firefly(f: DomFrame) = withTransform({
    translate(f.x, f.y + f.pivot)
    rotate(f.angle, Offset.Zero)
    translate(0f, -f.pivot)
    scale(f.wide * 58 / 120, f.tall * 58 / 120, Offset.Zero)
    translate(-60f, -112f)
}) {
    for (s in shapes) {
        var turn = 0f
        var pivot = Offset.Zero
        var shift = Offset.Zero
        when (s.part) {
            DomPart.LEFT_WING -> { turn = f.wing; pivot = Offset(26f, 62f) }
            DomPart.RIGHT_WING -> { turn = -f.wing; pivot = Offset(94f, 62f) }
            DomPart.FEELERS -> { turn = f.feeler; pivot = Offset(60f, 27f) }
            DomPart.LEFT_LEG -> { turn = f.leg; pivot = Offset(48f, 103f) }
            DomPart.RIGHT_LEG -> { turn = -f.leg; pivot = Offset(72f, 103f) }
            DomPart.GLOW, DomPart.BODY, DomPart.MARK -> {}
            f.eyes -> shift = Offset(f.lookX, f.lookY)
            f.mouth -> shift = Offset(f.lookX, f.lookY) * 0.6f
            else -> continue
        }
        withTransform({
            translate(shift.x, shift.y)
            rotate(turn, pivot)
        }) {
            when {
                s.part == DomPart.GLOW -> drawPath(s.path, glowPaint, f.glow)
                s.part == DomPart.BODY -> f.flush.let { if (it == null) drawPath(s.path, bodyPaint) else drawPath(s.path, rgb(it)) }
                s.stroke != null -> drawPath(s.path, s.color, style = s.stroke)
                else -> drawPath(s.path, s.color)
            }
        }
    }
}

private val bubbleStyle = lumusStyle(15f, 1.45f, 0f, FontWeight.SemiBold)

private fun DrawScope.words(f: DomFrame, stage: DomStage, measurer: TextMeasurer, quiet: Color) {
    val says = f.says
    if (says == null) {
        if (f.asleep) drawText(measurer.measure("z z", bubbleStyle.copy(color = quiet)), topLeft = Offset((f.x + 18) * density, (f.y - 64) * density))
        return
    }
    val text = measurer.measure(says, bubbleStyle.copy(color = if (stage.dark) Color(0xFFFFE9A6) else Color(0xFF4A3600)))
    val (w, h) = text.size.width / density + 24 to text.size.height / density + 9
    val b = stage.engine.bubble(w, h)
    val below = b.y > f.y
    val round = CornerRadius(14.dp.toPx())
    val sharp = CornerRadius(4.dp.toPx())
    val paper = Path().apply {
        addRoundRect(
            RoundRect(
                Rect(Offset(b.x * density, b.y * density), androidx.compose.ui.geometry.Size(w * density, h * density)),
                topLeft = if (below) sharp else round, topRight = round,
                bottomRight = if (b.onLeft) sharp else round, bottomLeft = if (b.onLeft || below) round else sharp,
            ),
        )
    }
    drawPath(paper, if (stage.dark) Color(0xFF40361A) else Color(0xFFFFF0BD))
    drawText(text, topLeft = Offset((b.x + 12) * density, (b.y + 4) * density))
}

/** The theme changing outwards from the firefly: the old picture with a growing hole in it. */
private class Reveal(val old: ImageBitmap, val from: Offset) {
    val share = Animatable(0f)
}

/**
 * [content] with the firefly over it. [page] names what is on screen, [eaten] the work that is
 * handed in, [last] whether nothing due today is left. TalkBack does not meet it.
 */
@Composable
fun DomBox(
    page: String,
    shown: Boolean,
    mood: DomMood,
    eaten: Set<String>,
    last: Boolean,
    frozen: Boolean,
    onRefresh: () -> Unit,
    content: @Composable () -> Unit,
) {
    val app = LocalContext.current.applicationContext as LumusApp
    val still = LocalReducedMotion.current || frozen
    val dark = app.themeMode.isDark(isSystemInDarkTheme())
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val stage = remember { DomStage(System.nanoTime().toUInt(), app.dom) }
    val measurer = rememberTextMeasurer(16)
    val quiet = lumus.ink3
    val layer = rememberGraphicsLayer()
    var capture by remember { mutableStateOf(false) }
    var reveal by remember { mutableStateOf<Reveal?>(null) }

    SideEffect {
        val key = page.hashCode()
        if (stage.page != key || stage.mood != mood || stage.dark != dark || stage.shown != shown) {
            stage.page = key
            stage.mood = mood
            stage.dark = dark
            stage.shown = shown
            stage.changed()
        }
    }
    LaunchedEffect(still) { stage.engine.setStill(still); stage.changed() }
    LaunchedEffect(app.dom) { stage.engine.setOn(seconds(), app.dom); stage.changed() }
    LaunchedEffect(shown, app.dom) { if (shown && app.dom) stage.run() }

    val before = remember { arrayOf(eaten) }
    LaunchedEffect(eaten) {
        val old = before[0]
        before[0] = eaten
        val now = seconds()
        // Work that arrives already handed in from a sync has no press behind it.
        val snack = stage.snack ?: return@LaunchedEffect
        if (!shown || !app.dom || now - snack.time > 5) return@LaunchedEffect
        if (!snack.undo && snack.key !in old && snack.key in eaten) stage.engine.eat(now, snack.at.point(), last)
        else if (snack.undo && snack.key in old && snack.key !in eaten) stage.engine.spit(now, snack.at.point())
        else return@LaunchedEffect
        stage.changed()
    }

    fun switchTheme() {
        val next = if (stage.dark) ThemeMode.Light else ThemeMode.Dark
        if (still) return app.selectTheme(next)
        scope.launch {
            capture = true
            repeat(2) { withFrameNanos {} }
            val old = runCatching { layer.toImageBitmap() }.getOrNull()
            capture = false
            if (old != null) {
                val at = stage.frame?.let { Offset(it.x, it.y - 22) * density.density } ?: Offset.Zero
                reveal = Reveal(old, at)
            }
            app.selectTheme(next)
            reveal?.run {
                share.animateTo(1f, tween(480, easing = FastOutSlowInEasing))
                reveal = null
            }
        }
    }

    val refresh by androidx.compose.runtime.rememberUpdatedState(onRefresh)
    CompositionLocalProvider(LocalDom provides if (app.dom) stage else null) {
        Box(
            Modifier.fillMaxSize()
                .onGloballyPositioned {
                    val size = it.size.width / density.density to it.size.height / density.density
                    if (stage.size != size) {
                        stage.size = size
                        stage.changed()
                    }
                }
                .then(if (shown && app.dom) Modifier.pointerInput(stage, still) {
                    awaitPointerEventScope { touch(stage, { switchTheme() }, { refresh() }) }
                } else Modifier),
        ) {
            Box(
                Modifier.fillMaxSize().drawWithContent {
                    if (capture) {
                        layer.record { this@drawWithContent.drawContent() }
                        drawLayer(layer)
                    } else drawContent()
                },
            ) { content() }
            reveal?.let { r ->
                Canvas(Modifier.fillMaxSize()) {
                    val far = hypot(maxOf(r.from.x, size.width - r.from.x), maxOf(r.from.y, size.height - r.from.y))
                    val hole = Path().apply { addOval(Rect(r.from, far * r.share.value)) }
                    clipPath(hole, ClipOp.Difference) { drawImage(r.old) }
                }
            }
            if (shown && app.dom) Canvas(Modifier.fillMaxSize()) {
                val f = stage.current()?.takeIf { it.visible } ?: return@Canvas
                scale(density.density, Offset.Zero) {
                    f.snack?.let { at ->
                        val radius = 12 * f.snackSize
                        drawCircle(stage.snack?.fill ?: Color.White, radius, Offset(at.x, at.y))
                        drawCircle(stage.snack?.ring ?: quiet, radius - f.snackSize, Offset(at.x, at.y), style = Stroke(2 * f.snackSize))
                    }
                    firefly(f)
                }
                words(f, stage, measurer, quiet)
            }
        }
    }
}

/** Takes the finger when it lands on the firefly or on the marker's line, and nothing else. */
private suspend fun androidx.compose.ui.input.pointer.AwaitPointerEventScope.touch(
    stage: DomStage, onTheme: () -> Unit, onRefresh: () -> Unit,
) {
    val engine = stage.engine
    while (true) {
        val down = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.changedToDownIgnoreConsumed() } ?: continue
        if (!stage.shown) continue
        val start = down.position / density
        engine.touched(seconds())
        val held = engine.hit(start.x, start.y, 8f)
        if (!held && !engine.onLine(start.x, start.y)) {
            stage.changed()
            continue
        }
        down.consume()
        if (held) engine.press(seconds(), start.x, start.y) else engine.pull(seconds(), start.x, 0f)
        stage.changed()
        var done = false
        try {
            while (!done) {
                val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                val at = change.position / density
                change.consume()
                if (!change.pressed) {
                    done = true
                    val wish = if (held) engine.release(seconds()) else engine.letGo(seconds())
                    if (wish) if (held) onTheme() else onRefresh()
                } else if (held) engine.drag(seconds(), at.x, at.y)
                else engine.pull(seconds(), at.x, at.y - start.y)
                stage.changed()
            }
        } finally {
            if (!done) {
                if (held) engine.cancel(seconds()) else engine.letGo(seconds())
                stage.changed()
            }
        }
    }
}

/** What the day looks like to it: [lessons] of today as start and end, [open] work still due today. */
fun domMood(now: Long, lessons: List<LongRange>, open: Boolean, zone: ZoneId = ZoneId.systemDefault()): DomMood = when {
    lessons.any { now >= it.first && now < it.last } -> DomMood.CLASS
    lessons.any { it.first - now in 1..120 } -> DomMood.HURRY
    open && Instant.ofEpochSecond(now).atZone(zone).hour >= 22 -> DomMood.LATE
    lessons.isNotEmpty() && lessons.all { it.last <= now } -> DomMood.OVER
    else -> DomMood.DAY
}
