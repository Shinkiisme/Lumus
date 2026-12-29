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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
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

/** The five destinations, always labelled, fixed to the bottom edge. */
@Composable
fun BottomBar(selected: Tab, choose: (Tab) -> Unit) {
    val view = LocalView.current
    // The design's 88dp includes the gesture area, so the inset counts towards the bottom space.
    val inset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val low = LocalConfiguration.current.screenHeightDp < 480
    CappedFontScale(1.15f) {
        Column(Modifier.fillMaxWidth().background(lumus.sheet)) {
            Hairline()
            Row(
                Modifier.fillMaxWidth().wrapContentWidth().widthIn(max = 640.dp)
                    .padding(start = 6.dp, end = 6.dp, top = if (low) 0.dp else 12.dp, bottom = maxOf(inset, if (low) 0.dp else 12.dp))
                    .selectableGroup(),
            ) {
                for (tab in Tab.entries) {
                    val active = tab == selected
                    // The press shows on the pill only, not across the whole cell.
                    val press = remember { MutableInteractionSource() }
                    val choice = Modifier.weight(1f).selectable(active, role = Role.Tab, interactionSource = press, indication = null) {
                        if (!active) performLightHaptic(view)
                        choose(tab)
                    }
                    @Composable fun mark() = Box(
                        Modifier.size(if (low) 40.dp else 60.dp, 32.dp).clip(CircleShape)
                            .background(if (active) lumus.blues else Color.Transparent).indication(press, ripple()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(tabIcon(tab, active), null, Modifier.size(23.dp), tint = if (active) lumus.blue else lumus.ink2)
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
                        name(Modifier.padding(top = 4.dp))
                    }
                }
            }
        }
    }
}
