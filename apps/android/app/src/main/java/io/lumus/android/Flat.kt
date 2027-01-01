package io.lumus.android

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.Role
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** Rows on the page itself: no card around them, no lines between them. */
@Composable
fun <T> Flat(items: List<T>, row: @Composable (T) -> Unit) = Column {
    items.forEach { Column(Modifier.flatInset()) { row(it) } }
}

/** Brings a [GroupRow], made for cards, out to the page margin. */
fun Modifier.flatInset(): Modifier = padding(horizontal = Edge)

/** A section's name on a flat page, with at most one way onward. */
@Composable
fun FlatHeading(text: String, action: String? = null, onAction: () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Edge, end = 8.dp, top = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
        if (action != null) LinkButton(onAction) { Text(action) }
    }
}

/** The filters that are on, each removable. */
@Composable
fun FilterChips(chips: List<String>, remove: (String) -> Unit) {
    FlowRow(Modifier.fillMaxWidth().padding(horizontal = Edge - 8.dp)) {
        for (chip in chips) Row(
            Modifier.clip(RoundedCornerShape(14.dp)).clickable(role = Role.Button, onClickLabel = "Bỏ lọc") { remove(chip) }.heightIn(min = 48.dp).padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(chip, color = lumus.blue)
            Icon(icon("close"), null, Modifier.padding(start = 4.dp).size(16.dp), tint = lumus.blue)
        }
    }
}

/** A choice behind ⋯. */
class MenuAction(val label: String, val iconName: String, val run: () -> Unit)

/** What is rarely needed waits behind one ⋯ button. */
@Composable
fun OverflowMenu(actions: List<MenuAction>, label: String = "Tuỳ chọn") {
    var open by remember { mutableStateOf(false) }
    Box {
        IconTap({ open = true }) {
            Icon(icon("more"), label, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        ActionMenu(actions, open) { open = false }
    }
}

@Composable
private fun ActionMenu(actions: List<MenuAction>, open: Boolean, dismiss: () -> Unit) {
    LumusMenu(open, dismiss) {
        for (action in actions) MenuLine(action.label, action.iconName) { dismiss(); action.run() }
    }
}

/** A long press and the accessibility actions expose the same choices as the reader. */
@Composable
internal fun MenuRow(actions: List<MenuAction>, onClick: () -> Unit, touch: MutableInteractionSource? = null, content: @Composable () -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box(Modifier.fillMaxWidth().rowGround().combinedClickable(touch, LocalIndication.current, onClick = onClick, onLongClickLabel = "Tuỳ chọn",
        onLongClick = { open = true }).semantics {
        customActions = actions.map { choice ->
            CustomAccessibilityAction(choice.label) { choice.run(); true }
        }
    }) {
        content()
        ActionMenu(actions, open) { open = false }
    }
}
