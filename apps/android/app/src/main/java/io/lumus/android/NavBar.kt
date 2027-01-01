package io.lumus.android

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.LocalIndication
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.sin
import kotlinx.coroutines.launch

// How far the thread hangs down under the open tab, in dp.
private const val Dip = 17f

/**
 * The five destinations, always labelled, fixed to the bottom edge. The bar hangs on a thread that gives
 * way over the open one, where a light shines down on it. Where a page has no time marker Đóm takes the
 * place of that light.
 */
@Composable
fun BottomBar(selected: Tab, choose: (Tab) -> Unit) {
    val view = LocalView.current
    val reduced = LocalReducedMotion.current
    val stage = LocalDom.current
    val density = LocalDensity.current
    // The design's 96dp includes the gesture area, so the inset counts towards the bottom space.
    val inset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val low = LocalConfiguration.current.screenHeightDp < 480
    val count = Tab.entries.size
    val at = remember { Animatable(selected.ordinal.toFloat()) }
    // 1 at rest; the thread swings a little when the light or Đóm comes down on it.
    val weight = remember { Animatable(1f) }
    val seat = remember { Animatable(0f) }
    // Also this bar's key on the stage: a bar that fades out late takes away only its own place.
    val before = remember { arrayOf(selected) }
    LaunchedEffect(selected, reduced) {
        val to = selected.ordinal.toFloat()
        if (reduced) at.snapTo(to) else {
            if (before[0] != selected) launch {
                weight.snapTo(.35f)
                weight.animateTo(1f, spring(.3f, 420f))
            }
            at.animateTo(to, spring(.68f, 220f))
        }
        before[0] = selected
    }
    val riding = stage?.riding == true && !low
    LaunchedEffect(riding, reduced) {
        if (riding && !reduced) launch { weight.animateTo(1f, spring(.3f, 420f), initialVelocity = 7f) }
        seat.animateTo(if (riding) 1f else 0f, calm(reduced, tween(160)))
    }
    var place by remember { mutableStateOf<Pair<Offset, Float>?>(null) }
    // Read here and not in the effect: a bar that only moved must compose again to say so.
    val perch = place?.takeUnless { low }?.let { (from, wide) ->
        Offset(from.x + 6 + (wide - 12) / count * (selected.ordinal + .5f), from.y + Dip)
    }
    SideEffect { stage?.dip(before, perch) }
    DisposableEffect(stage) { onDispose { stage?.dip(before, null) } }
    val ink = threads
    CappedFontScale(1.15f) {
        // On a wide screen the thread still runs from edge to edge, and the tabs keep to the middle.
        Box(Modifier.fillMaxWidth().background(lumus.sheet), contentAlignment = Alignment.TopCenter) {
            Row(
                Modifier.fillMaxWidth().wrapContentWidth().widthIn(max = 640.dp)
                    .onGloballyPositioned { place = it.positionInRoot() / density.density to it.size.width / density.density }
                    .drawBehind {
                        val cell = (size.width - 12.dp.toPx()) / count
                        val x = 6.dp.toPx() + cell * (at.value + .5f)
                        val deep = (if (low) 5f else Dip) * weight.value.dp.toPx()
                        val y = 1.dp.toPx()
                        val reach = (if (low) 30 else 60).dp.toPx()
                        val far = 4000.dp.toPx()
                        if (!low) {
                            // What the light shows below it.
                            val cone = Path().apply {
                                moveTo(x - 9.dp.toPx(), deep + 4.dp.toPx()); lineTo(x + 9.dp.toPx(), deep + 4.dp.toPx())
                                lineTo(x + 25.dp.toPx(), deep + 54.dp.toPx()); lineTo(x - 25.dp.toPx(), deep + 54.dp.toPx()); close()
                            }
                            drawPath(cone, Brush.verticalGradient(listOf(ink.lit.copy(alpha = .42f), ink.lit.copy(alpha = 0f)), deep, deep + 54.dp.toPx()), alpha = ink.glow)
                        }
                        drawLine(ink.thread, Offset(-far, y), Offset(x - reach, y), 2.dp.toPx())
                        drawLine(ink.thread, Offset(x + reach, y), Offset(far, y), 2.dp.toPx())
                        thread(Offset(x - reach, y), Offset(x, y + deep), Offset(x + reach, y), ink.thread, 2.dp.toPx())
                        if (seat.value < 1f) {
                            val r = (if (low) 4.5f else 7.5f).dp.toPx() * (1 - seat.value)
                            val on = Offset(x, y + deep - r)
                            trail(Offset(x - (at.velocity * 9).coerceIn(-60f, 60f).dp.toPx(), on.y), on, 4.dp.toPx() * (1 - seat.value), ink)
                            bead(on, r, 1f, ink, tall = 1 - (abs(at.velocity) * .03f).coerceAtMost(.2f))
                        }
                    }
                    .padding(start = 6.dp, end = 6.dp, top = if (low) 6.dp else 24.dp, bottom = maxOf(inset, if (low) 0.dp else 12.dp))
                    .selectableGroup(),
            ) {
                for (tab in Tab.entries) {
                    val active = tab == selected
                    val press = remember { MutableInteractionSource() }
                    val choice = Modifier.weight(1f).clip(RoundedCornerShape(14.dp))
                        .selectable(active, role = Role.Tab, interactionSource = press, indication = LocalIndication.current) {
                            if (!active) performLightHaptic(view)
                            choose(tab)
                        }.pressScale(press, .94f)
                    val turn by animateFloatAsState(if (active) 1f else 0f, if (reduced) snap() else spring(.55f, 260f), label = "tab")
                    val tint by animateColorAsState(if (active) lumus.blue else lumus.ink2, calm(reduced, tween(200)), label = "tint")
                    @Composable fun mark() = Icon(tabIcon(tab, active), null, Modifier.size(24.dp).graphicsLayer {
                        when (tab) {
                            // The sun rolls and the glass is turned over; both end as they began.
                            Tab.TODAY -> rotationZ = turn * 90
                            Tab.DEADLINES -> rotationZ = turn * 180
                            else -> translationY = -sin(PI.toFloat() * turn.coerceIn(0f, 1f)) * 5.dp.toPx()
                        }
                    }, tint = tint)
                    @Composable fun name(modifier: Modifier) = Text(
                        tab.label, modifier,
                        style = lumusStyle(12f, 1.45f, -0.01f, if (active) FontWeight.SemiBold else FontWeight.Medium),
                        color = if (active) lumus.ink else lumus.ink2,
                        textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis,
                    )
                    // A phone on its side has little height: the label sits beside the icon.
                    if (low) Row(choice.heightIn(min = 48.dp), Arrangement.Center, Alignment.CenterVertically) {
                        mark()
                        name(Modifier.padding(start = 6.dp))
                    } else Column(choice.heightIn(min = 50.dp).padding(top = 2.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        mark()
                        name(Modifier.padding(top = 4.dp))
                    }
                }
            }
        }
    }
}
