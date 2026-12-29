package io.lumus.android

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
    CappedFontScale(1.15f) {
        Column(Modifier.fillMaxWidth().background(lumus.sheet)) {
            Hairline()
            Row(
                Modifier.fillMaxWidth().wrapContentWidth().widthIn(max = 640.dp)
                    .padding(start = 6.dp, end = 6.dp, top = 12.dp, bottom = maxOf(inset, 12.dp))
                    .selectableGroup(),
            ) {
                for (tab in Tab.entries) {
                    val active = tab == selected
                    // The press shows on the pill only, not across the whole cell.
                    val press = remember { MutableInteractionSource() }
                    Column(
                        Modifier.weight(1f).selectable(active, role = Role.Tab, interactionSource = press, indication = null) {
                            if (!active) performLightHaptic(view)
                            choose(tab)
                        },
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Box(
                            Modifier.size(60.dp, 32.dp).clip(CircleShape).background(if (active) lumus.blues else Color.Transparent).indication(press, ripple()),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(tabIcon(tab, active), null, Modifier.size(23.dp), tint = if (active) lumus.blue else lumus.ink2)
                        }
                        Text(
                            tab.label, Modifier.padding(top = 4.dp),
                            style = lumusStyle(12f, 1.45f, -0.01f, if (active) FontWeight.SemiBold else FontWeight.Medium),
                            color = if (active) lumus.ink else lumus.ink2,
                            textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
    }
}
