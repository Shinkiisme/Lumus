package io.lumus.android

import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.indication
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
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.LocalIndication
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.sin

/** The five destinations, always labelled, fixed to the bottom edge. The logo's bar leans over to the open one. */
@Composable
fun BottomBar(selected: Tab, choose: (Tab) -> Unit) {
    val view = LocalView.current
    val reduced = LocalReducedMotion.current
    // The design's 88dp includes the gesture area, so the inset counts towards the bottom space.
    val inset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val low = LocalConfiguration.current.screenHeightDp < 480
    val at = remember { Animatable(selected.ordinal.toFloat()) }
    LaunchedEffect(selected, reduced) {
        val to = selected.ordinal.toFloat()
        if (reduced) at.snapTo(to) else at.animateTo(to, spring(.72f, 380f))
    }
    val blue = lumus.blue
    CappedFontScale(1.15f) {
        Column(Modifier.fillMaxWidth().background(lumus.sheet)) {
            Hairline()
            Row(
                Modifier.fillMaxWidth().wrapContentWidth().widthIn(max = 640.dp)
                    .padding(start = 6.dp, end = 6.dp, top = if (low) 0.dp else 10.dp, bottom = maxOf(inset, if (low) 0.dp else 12.dp))
                    .then(if (low) Modifier else Modifier.drawBehind {
                        val bar = Size(62.dp.toPx(), 34.dp.toPx())
                        val cell = size.width / Tab.entries.size
                        // It leans into its way, then stands at the logo's slant again.
                        val lean = (1 + at.velocity * .07f).coerceIn(-.4f, 1.7f)
                        drawPath(leanPath(bar, 9.dp.toPx(), lean, Offset(cell * (at.value + .5f) - bar.width / 2, 0f)), blue)
                    })
                    .selectableGroup(),
            ) {
                for (tab in Tab.entries) {
                    val active = tab == selected
                    // The press shows on the bar only, not across the whole cell.
                    val press = remember { MutableInteractionSource() }
                    val choice = Modifier.weight(1f).selectable(active, role = Role.Tab, interactionSource = press, indication = null) {
                        if (!active) performLightHaptic(view)
                        choose(tab)
                    }
                    // White only once the bar is really behind it.
                    val covered by remember(tab, low, active) { derivedStateOf { if (low) active else abs(at.value - tab.ordinal) < .4f } }
                    val turn by animateFloatAsState(if (active) 1f else 0f, if (reduced) snap() else spring(.55f, 260f), label = "tab")
                    @Composable fun mark() = Box(
                        Modifier.size(if (low) 46.dp else 62.dp, if (low) 30.dp else 34.dp).clip(Lean(9.dp))
                            .background(if (active && low) blue else Color.Transparent).indication(press, LocalIndication.current),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(tabIcon(tab, active), null, Modifier.size(23.dp).graphicsLayer {
                            when (tab) {
                                // The sun rolls and the glass is turned over; both end as they began.
                                Tab.TODAY -> rotationZ = turn * 90
                                Tab.DEADLINES -> rotationZ = turn * 180
                                else -> translationY = -sin(PI.toFloat() * turn.coerceIn(0f, 1f)) * 5.dp.toPx()
                            }
                        }, tint = if (covered) lumus.onBlue else lumus.ink2)
                    }
                    @Composable fun name(modifier: Modifier) = Text(
                        tab.label, modifier,
                        style = lumusStyle(12f, 1.45f, -0.01f, if (active) FontWeight.SemiBold else FontWeight.Medium),
                        color = if (active) lumus.ink else lumus.ink2,
                        textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis,
                    )
                    // A phone on its side has little height: the label sits beside the icon.
                    if (low) Row(choice.heightIn(min = 48.dp), Arrangement.Center, Alignment.CenterVertically) {
                        mark()
                        name(Modifier.padding(start = 4.dp))
                    } else Column(choice, horizontalAlignment = Alignment.CenterHorizontally) {
                        mark()
                        name(Modifier.padding(top = 5.dp))
                    }
                }
            }
        }
    }
}
