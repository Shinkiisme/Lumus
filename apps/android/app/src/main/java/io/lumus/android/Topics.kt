package io.lumus.android

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

// The topics of the school news, each a small drawn thing of 48 by 48. It looks up when touched.

private class Ink(d: String, val color: Long, val line: Float = 0f) {
    val path by lazy { PathParser().parsePathString(d).toPath() }
}
private class Thing(val left: Float, val right: Float, val eyes: Float, val turn: Float, val inks: List<Ink>)

private val things = mapOf(
    "Học vụ" to Thing(15.5f, 32.5f, 24f, 0f, listOf(
        Ink("M24 13C18 8 10 8 5 10v28c5-2 13-2 19 3 6-5 14-5 19-3V10c-5-2-13-2-19 3Z", 0xFF3FA77B),
        Ink("M24 15c-5-4-11-4.6-16-3.3v22.5c5-1.2 11-.7 16 3.3 5-4 11-4.5 16-3.3V11.7C35 10.4 29 11 24 15Z", 0xFFD6F3E5),
        Ink("M24 15v22.5", 0xFF3FA77B, 2f),
    )),
    "Học phí & học bổng" to Thing(11.5f, 22.5f, 20f, 0f, listOf(
        Ink("M13 36v6h6v-4M30 38v4h6v-7", 0xFFD9698C),
        Ink("M10 15l2-8 8 4Z", 0xFFD9698C),
        Ink("M6 25a18 14 0 1 0 36 0a18 14 0 1 0 -36 0Z", 0xFFF5A3BB),
        Ink("M41 21q6-1 4-6", 0xFFD9698C, 2.4f),
        Ink("M21 13.5h9", 0xFFA83F62, 2.8f),
        Ink("M8 28a6 4.8 0 1 0 12 0a6 4.8 0 1 0 -12 0Z", 0xFFD9698C),
        Ink("M10.9 28a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0Z", 0xFF7C2442),
        Ink("M14.9 28a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0Z", 0xFF7C2442),
    )),
    "Tốt nghiệp" to Thing(19f, 29f, 33f, 0f, listOf(
        Ink("M11 22v12c0 4 6 7 13 7s13-3 13-7V22Z", 0xFF8A74E0),
        Ink("M24 7 2 18l22 11 22-11Z", 0xFF5C45BD),
        Ink("M42 20v12", 0xFFF0B93A, 2.4f),
        Ink("M39 34a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z", 0xFFF0B93A),
    )),
    "Rèn luyện & hành chính" to Thing(19f, 29f, 23f, 0f, listOf(
        Ink("M15 8h18a7 7 0 0 1 7 7v22a7 7 0 0 1 -7 7h-18a7 7 0 0 1 -7 -7v-22a7 7 0 0 1 7 -7Z", 0xFF2F9AA8),
        Ink("M16 13h16a3.5 3.5 0 0 1 3.5 3.5v19.5a3.5 3.5 0 0 1 -3.5 3.5h-16a3.5 3.5 0 0 1 -3.5 -3.5v-19.5a3.5 3.5 0 0 1 3.5 -3.5Z", 0xFFDCF4F6),
        Ink("M20 4h8a4 4 0 0 1 4 4v1a4 4 0 0 1 -4 4h-8a4 4 0 0 1 -4 -4v-1a4 4 0 0 1 4 -4Z", 0xFF1B6F7B),
        Ink("M19 33h10", 0xFF2F9AA8, 2.6f),
    )),
    "Sự kiện" to Thing(14f, 24f, 25f, -9f, listOf(
        Ink("M4 15a4 4 0 0 1 4-4h32a4 4 0 0 1 4 4v5a4.5 4.5 0 0 0 0 9v5a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4v-5a4.5 4.5 0 0 0 0-9Z", 0xFFF08A5D),
        Ink("M32 14v1M32 20v1M32 26v1M32 32v1", 0xFFFDE3D5, 2.2f),
    )),
    "Thực tập & việc làm" to Thing(14f, 34f, 32f, 0f, listOf(
        Ink("M17 14v-4a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v4", 0xFF8A5527, 3.2f),
        Ink("M11 13h26a7 7 0 0 1 7 7v14a7 7 0 0 1 -7 7h-26a7 7 0 0 1 -7 -7v-14a7 7 0 0 1 7 -7Z", 0xFFC98A4B),
        Ink("M4 20a7 7 0 0 1 7-7h26a7 7 0 0 1 7 7v4q-20 7-40 0Z", 0xFFA96D33),
        Ink("M22.5 23.5h3a2 2 0 0 1 2 2v2a2 2 0 0 1 -2 2h-3a2 2 0 0 1 -2 -2v-2a2 2 0 0 1 2 -2Z", 0xFFF6D9A6),
    )),
)
private val other = Thing(14f, 25f, 22f, 0f, listOf(
    Ink("M14 31v7a3.5 3.5 0 0 0 7 0v-5", 0xFF3B64C9),
    Ink("M6 18a4 4 0 0 1 4-4h12L38 6v34l-16-7H10a4 4 0 0 1-4-4Z", 0xFF6F93EE),
    Ink("M34 8l4-2v34l-4-1.8Z", 0xFF3B64C9),
    Ink("M42 18q3.5 5 0 10", 0xFF3B64C9, 2.6f),
))

private val eye = Color(0xFF1B2238)
private val light = Color(0xFFFFBE2E)
private val halo = Brush.radialGradient(.35f to light.copy(alpha = .6f), 1f to light.copy(alpha = 0f), center = Offset(44f, 3f), radius = 10.5f)

/** [awake] it leans and shows its face; a light sits on its corner while the post is [new]. */
@Composable
internal fun TopicThing(topic: String, size: Dp, awake: Boolean = false, new: Boolean = false, modifier: Modifier = Modifier) {
    val reduced = LocalReducedMotion.current
    val up by animateFloatAsState(if (awake) 1f else 0f, calm(reduced, spring(.45f, 500f)), label = "awake")
    val lit by animateFloatAsState(if (new) 1f else 0f, calm(reduced, spring(.6f, 300f)), label = "new")
    val thing = things[topic] ?: other
    Canvas(modifier.size(size)) {
        val k = this.size.width / 48f
        withTransform({ scale(k, k, Offset.Zero) }) {
            withTransform({ rotate(-7f * up, Offset(24f, 24f)); val s = 1 + .08f * up; scale(s, s, Offset(24f, 24f)) }) {
                withTransform({ rotate(thing.turn, Offset(24f, 24f)) }) {
                    for (ink in thing.inks) {
                        if (ink.line > 0) drawPath(ink.path, Color(ink.color), style = Stroke(ink.line, cap = StrokeCap.Round))
                        else drawPath(ink.path, Color(ink.color))
                    }
                }
                val seen = up.coerceIn(0f, 1f)
                if (seen > .05f) {
                    for (x in listOf(thing.left, thing.right)) drawCircle(eye, 2f, Offset(x, thing.eyes), seen)
                    val mid = (thing.left + thing.right) / 2
                    drawLine(eye, Offset(mid - 1.8f, thing.eyes + 4), Offset(mid + 1.8f, thing.eyes + 4), 1.5f, StrokeCap.Round, alpha = seen)
                }
            }
            if (lit > .02f) {
                drawCircle(halo, 10.5f * lit, Offset(44f, 3f))
                drawCircle(light, 5.6f * lit, Offset(44f, 3f))
            }
        }
    }
}

/** The topics on a thread: the light hangs under the chosen one and can be dragged to another. */
@Composable
internal fun TopicStrip(topics: List<String>, chosen: String?, modifier: Modifier = Modifier, pick: (String?) -> Unit) {
    if (topics.isEmpty()) return
    val view = LocalView.current
    val choose by rememberUpdatedState(pick)
    var drag by remember { mutableStateOf<Float?>(null) }
    BoxWithConstraints(modifier.fillMaxWidth()) {
        // Large text or a narrow screen leaves no room for the names, so then the row slides instead.
        val scale = LocalDensity.current.fontScale
        val slides = 57.dp * topics.size * scale > maxWidth
        val wide = if (slides) 62.dp * topics.size * scale else maxWidth
        Row(
            (if (slides) Modifier.horizontalScroll(rememberScrollState()) else Modifier).width(wide)
                .lightUnder(topics.indexOf(chosen), topics.size, drag)
                .then(if (slides) Modifier else Modifier.pointerInput(topics) {
                    fun at(x: Float) = (x / (size.width / topics.size) - .5f).coerceIn(0f, topics.size - 1f)
                    detectHorizontalDragGestures(
                        onDragStart = { drag = at(it.x) },
                        onDragCancel = { drag = null },
                        onDragEnd = { drag?.let { choose(topics[it.roundToInt()]) }; drag = null },
                    ) { change, _ ->
                        change.consume()
                        val next = at(change.position.x)
                        if (next.roundToInt() != drag?.roundToInt()) performLightHaptic(view)
                        drag = next
                    }
                })
                .padding(bottom = 22.dp),
        ) {
            val near = drag?.roundToInt()
            topics.forEachIndexed { i, topic ->
                val on = if (near != null) near == i else topic == chosen
                val touch = remember { MutableInteractionSource() }
                val held by touch.collectIsPressedAsState()
                Column(
                    Modifier.weight(1f).clip(RoundedCornerShape(14.dp))
                        .selectable(topic == chosen, touch, LocalIndication.current, role = Role.Tab) { pick(topic.takeIf { it != chosen }) }
                        .heightIn(min = 68.dp).padding(top = 5.dp, bottom = 2.dp),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    TopicThing(topic, 32.dp, awake = on || held)
                    Text(
                        topicName(topic).replace(", ", ",\n"), color = if (on) lumus.blue else lumus.ink2, textAlign = TextAlign.Center, softWrap = topic == "Tốt nghiệp",
                        style = lumusStyle(11.5f, 1.2f, -.012f, if (on) FontWeight.SemiBold else FontWeight.Medium),
                    )
                }
            }
        }
    }
}

/** "Học phí & học bổng" as the app writes it. */
internal fun topicName(topic: String) = topic.replace(" & ", ", ")
