package io.lumus.android

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow

private fun spot(tab: Tab) = when (tab) {
    Tab.TODAY -> TourSpot.TAB_TODAY
    Tab.DEADLINES -> TourSpot.TAB_DEADLINES
    Tab.CALENDAR -> TourSpot.TAB_CALENDAR
    Tab.SUBJECTS -> TourSpot.TAB_SUBJECTS
    Tab.NEWS -> TourSpot.TAB_NEWS
}

/** The five destinations, always labelled, fixed to the bottom edge. */
@Composable
fun BottomBar(selected: Tab, choose: (Tab) -> Unit) {
    val colors = MaterialTheme.colorScheme
    val view = LocalView.current
    CappedFontScale(1.3f) {
        Column {
            Hairline()
            NavigationBar(containerColor = colors.background) {
                for (tab in Tab.entries) {
                    val active = tab == selected
                    NavigationBarItem(
                        selected = active,
                        onClick = {
                            if (!active) performLightHaptic(view)
                            choose(tab)
                        },
                        modifier = Modifier.tourSpot(spot(tab)),
                        icon = { Icon(tabIcon(tab), null) },
                        label = {
                            Text(
                                tab.label,
                                textAlign = TextAlign.Center,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                            )
                        },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = colors.primary,
                            selectedTextColor = colors.onSurface,
                            indicatorColor = colors.primaryContainer,
                            unselectedIconColor = colors.onSurfaceVariant,
                            unselectedTextColor = colors.onSurfaceVariant,
                        ),
                    )
                }
            }
        }
    }
}
