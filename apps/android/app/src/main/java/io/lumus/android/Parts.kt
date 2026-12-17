package io.lumus.android

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SelectableChipColors
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

// Lumus's pieces on a phone: hairline groups instead of shadowed cards, the desktop's timeline rows,
// day headers ruled to the edge, a segmented switch, selection sheets and one blue for what matters.

/** Side margin of every page. */
val Gutter = 16.dp

fun pagePadding() = PaddingValues(start = Gutter, end = Gutter, top = 8.dp, bottom = 32.dp)

private val Tabular: TextStyle
    @Composable get() = MaterialTheme.typography.bodyLarge.copy(fontFeatureSettings = "tnum")

@Composable
fun Muted(text: String, modifier: Modifier = Modifier, small: Boolean = false, maxLines: Int = Int.MAX_VALUE) = Text(
    text,
    modifier,
    style = if (small) MaterialTheme.typography.bodySmall else MaterialTheme.typography.bodyMedium,
    color = MaterialTheme.colorScheme.onSurfaceVariant,
    maxLines = maxLines,
    overflow = TextOverflow.Ellipsis,
)

@Composable
fun Hairline(modifier: Modifier = Modifier, start: Dp = 0.dp) =
    HorizontalDivider(modifier.padding(start = start), thickness = 1.dp, color = MaterialTheme.colorScheme.outlineVariant)

/** The page's state in one muted sentence, right under the top bar. */
@Composable
fun Summary(text: String) = Muted(text, Modifier.padding(bottom = 4.dp), small = true)

@Composable
fun SectionHeader(text: String, action: String? = null, onAction: () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 6.dp).heightIn(min = 32.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
        if (action != null) {
            TextButton(onClick = onAction, contentPadding = PaddingValues(horizontal = 8.dp)) { Text(action) }
        }
    }
}

/** A day's name, what it holds, then a hairline to the edge, as the desktop heads each day. */
@Composable
fun DayHeader(name: String, meta: String, color: Color = MaterialTheme.colorScheme.onSurface) {
    Row(Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(name, style = MaterialTheme.typography.titleMedium, color = color)
        if (meta.isNotEmpty()) Muted(meta, Modifier.padding(start = 8.dp), small = true)
        Box(Modifier.padding(start = 12.dp).weight(1f).height(1.dp).background(MaterialTheme.colorScheme.outlineVariant))
    }
}

/** Rows that belong together, on sky behind a hairline. */
@Composable
fun Group(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val shape = MaterialTheme.shapes.large
    Column(
        modifier.fillMaxWidth().clip(shape)
            .background(MaterialTheme.colorScheme.surfaceContainer)
            .border(1.dp, MaterialTheme.colorScheme.outlineVariant, shape),
        content = content,
    )
}

/** A [Group] of one row per item, split by hairlines. */
@Composable
fun <T> GroupOf(items: List<T>, modifier: Modifier = Modifier, row: @Composable (T) -> Unit) = Group(modifier) {
    items.forEachIndexed { i, item ->
        if (i > 0) Hairline(start = Gutter)
        row(item)
    }
}

/** A line of a group: a title, an optional muted line, and whatever sits at its end. */
@Composable
fun GroupRow(
    title: String,
    sub: String? = null,
    onClick: (() -> Unit)? = null,
    leading: (@Composable () -> Unit)? = null,
    chevron: Boolean = false,
    titleColor: Color = MaterialTheme.colorScheme.onSurface,
    switchState: Boolean? = null,
    trailing: (@Composable RowScope.() -> Unit)? = null,
) {
    Row(
        Modifier.fillMaxWidth()
            .then(
                when {
                    switchState != null && onClick != null ->
                        Modifier.toggleable(value = switchState, role = Role.Switch, onValueChange = { onClick() })
                    onClick != null -> Modifier.clickable(onClick = onClick)
                    else -> Modifier
                },
            )
            .heightIn(min = 56.dp)
            .padding(start = Gutter, end = if (trailing != null) 8.dp else Gutter, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) {
            leading()
            Spacer(Modifier.width(14.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(title, color = titleColor, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (!sub.isNullOrEmpty()) Muted(sub, maxLines = 3)
        }
        if (trailing != null) {
            Spacer(Modifier.width(8.dp))
            trailing()
        }
        if (chevron) {
            Icon(icon("right"), null, Modifier.padding(start = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

/** The desktop's rail: a dot on a thin line that joins the rows above and below. */
@Composable
private fun Rail(active: Boolean, above: Boolean, below: Boolean) {
    val line = MaterialTheme.colorScheme.outline.copy(alpha = 0.55f)
    val dot = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline
    Column(Modifier.width(12.dp).fillMaxHeight(), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.width(1.dp).weight(1f).background(if (above) line else Color.Transparent))
        Box(
            Modifier.size(12.dp).clip(CircleShape)
                .background(if (active) dot else MaterialTheme.colorScheme.background)
                .border(2.dp, dot, CircleShape),
        )
        Box(Modifier.width(1.dp).weight(1f).background(if (below) line else Color.Transparent))
    }
}

/**
 * One timed thing on a day: the time, the rail, then what it is. The next one stands out on the
 * desktop's "next" colour; past or cancelled ones fade.
 */
@Composable
fun TimelineRow(
    time: String,
    title: String,
    subtitle: String = "",
    note: String? = null,
    remain: String = "",
    above: String? = null,
    below: String? = null,
    active: Boolean = false,
    faded: Boolean = false,
    struck: Boolean = false,
    urgent: Boolean = false,
    first: Boolean = true,
    last: Boolean = true,
    onClick: (() -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val colors = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().height(IntrinsicSize.Min)
            .clip(MaterialTheme.shapes.medium)
            .background(if (active) nextColor else Color.Transparent)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(start = 4.dp, end = if (trailing != null) 0.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.widthIn(min = 48.dp), horizontalAlignment = Alignment.End) {
            above?.let { Muted(it, small = true) }
            Text(
                time,
                style = Tabular,
                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                color = if (active) colors.primary else if (faded) colors.onSurfaceVariant else colors.onSurface,
            )
            below?.let { Text(it, style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"), color = colors.onSurfaceVariant) }
        }
        Spacer(Modifier.width(10.dp))
        Rail(active, !first, !last)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f).padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                title,
                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                color = if (faded) colors.onSurfaceVariant else colors.onSurface,
                textDecoration = if (struck) TextDecoration.LineThrough else null,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            if (subtitle.isNotEmpty()) Muted(subtitle, maxLines = 2)
            if (!note.isNullOrEmpty()) {
                Text(
                    note,
                    style = MaterialTheme.typography.labelMedium,
                    color = colors.onSurfaceVariant,
                )
            }
            if (remain.isNotEmpty()) {
                Text(
                    remain,
                    style = MaterialTheme.typography.labelLarge,
                    color = when {
                        urgent -> colors.error
                        active -> colors.primary
                        else -> colors.onSurfaceVariant
                    },
                )
            }
        }
        trailing?.invoke()
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChoiceSheet(title: String, dismiss: () -> Unit, content: LazyListScope.() -> Unit) {
    ModalBottomSheet(
        onDismissRequest = dismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = MaterialTheme.colorScheme.surface,
    ) {
        Text(title, Modifier.padding(horizontal = Gutter), style = MaterialTheme.typography.titleLarge)
        LazyColumn(contentPadding = pagePadding(), content = content)
    }
}

@Composable
fun ChoiceRow(text: String, selected: Boolean, note: String? = null, count: String? = null, onClick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().clip(MaterialTheme.shapes.medium)
            .background(if (selected) colors.primaryContainer else colors.surface)
            .selectable(selected, role = Role.RadioButton, onClick = onClick)
            .heightIn(min = 52.dp).padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(text, color = if (selected) colors.primary else colors.onSurface)
            if (note != null) Muted(note, small = true)
        }
        if (selected) Icon(icon("done"), null, Modifier.size(20.dp), tint = colors.primary)
        if (count != null) Muted(count)
    }
}

/** The desktop's segmented switch: a hover-grey track with the chosen part on paper. */
@Composable
fun Segmented(options: List<String>, selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    Row(
        modifier.fillMaxWidth().clip(MaterialTheme.shapes.medium).background(colors.secondaryContainer),
    ) {
        options.forEachIndexed { i, label ->
            val on = i == selected
            Box(
                Modifier.weight(if (options.size > 2) (label.length + 4).toFloat() else 1f)
                    .heightIn(min = 48.dp)
                    .selectable(on, onClick = { onSelect(i) }, role = Role.Tab)
                    .padding(
                        top = 4.dp, bottom = 4.dp,
                        start = if (i == 0) 4.dp else 2.dp,
                        end = if (i == options.lastIndex) 4.dp else 2.dp,
                    ),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier.fillMaxWidth().heightIn(min = 40.dp).clip(RoundedShape8)
                        .background(if (on) colors.background else Color.Transparent)
                        .padding(horizontal = 6.dp, vertical = 4.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        label,
                        style = if (on) MaterialTheme.typography.labelLarge else MaterialTheme.typography.bodyMedium,
                        color = if (on) colors.onSurface else colors.onSurfaceVariant,
                        textAlign = TextAlign.Center,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

private val RoundedShape8 = androidx.compose.foundation.shape.RoundedCornerShape(8.dp)

@Composable
fun SearchField(value: String, onChange: (String) -> Unit, placeholder: String, autoFocus: Boolean = false) {
    val colors = MaterialTheme.colorScheme
    val focus = LocalFocusManager.current
    val requester = remember { FocusRequester() }
    LaunchedEffect(autoFocus) {
        if (autoFocus) requester.requestFocus()
    }
    BasicTextField(
        value = value,
        onValueChange = onChange,
        modifier = Modifier.fillMaxWidth().focusRequester(requester),
        singleLine = true,
        textStyle = MaterialTheme.typography.bodyLarge.copy(color = colors.onSurface),
        cursorBrush = SolidColor(colors.primary),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { focus.clearFocus() }),
        decorationBox = { field ->
            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp).clip(MaterialTheme.shapes.medium)
                    .background(colors.surfaceContainer)
                    .border(1.dp, colors.outlineVariant, MaterialTheme.shapes.medium)
                    .padding(start = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(icon("search"), null, Modifier.size(20.dp), tint = colors.onSurfaceVariant)
                Spacer(Modifier.width(10.dp))
                Box(Modifier.weight(1f).padding(vertical = 8.dp)) {
                    if (value.isEmpty()) Text(placeholder, color = colors.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
                if (value.isNotEmpty()) {
                    IconButton(onClick = { onChange("") }) {
                        Icon(icon("close"), "Xoá tìm kiếm", Modifier.size(18.dp), tint = colors.onSurfaceVariant)
                    }
                } else {
                    Spacer(Modifier.width(14.dp))
                }
            }
        },
    )
}

@Composable
fun lumusFilterChipColors(): SelectableChipColors {
    val colors = MaterialTheme.colorScheme
    return FilterChipDefaults.filterChipColors(
        containerColor = Color.Transparent,
        labelColor = colors.onSurfaceVariant,
        selectedContainerColor = colors.primaryContainer,
        selectedLabelColor = colors.primary,
        selectedLeadingIconColor = colors.primary,
    )
}

@Composable
fun lumusFilterChipBorder(selected: Boolean): BorderStroke = FilterChipDefaults.filterChipBorder(
    enabled = true,
    selected = selected,
    borderColor = MaterialTheme.colorScheme.outlineVariant,
    selectedBorderColor = Color.Transparent,
    borderWidth = 1.dp,
    selectedBorderWidth = 0.dp,
)

enum class Kind { Primary, Tint, Quiet, Danger }

@Composable
fun LButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: Kind = Kind.Primary,
    leading: ImageVector? = null,
    enabled: Boolean = true,
) {
    val colors = MaterialTheme.colorScheme
    val shape = MaterialTheme.shapes.medium
    val content: @Composable RowScope.() -> Unit = {
        if (leading != null) {
            Icon(leading, null, Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
        }
        Text(text, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
    when (kind) {
        Kind.Primary -> Button(onClick, modifier, enabled, shape = shape, content = content)
        Kind.Tint -> Button(
            onClick, modifier, enabled, shape = shape,
            colors = ButtonDefaults.buttonColors(containerColor = colors.primaryContainer, contentColor = colors.primary),
            content = content,
        )
        Kind.Quiet -> TextButton(onClick, modifier, enabled, shape = shape, content = content)
        Kind.Danger -> TextButton(
            onClick, modifier, enabled, shape = shape,
            colors = ButtonDefaults.textButtonColors(contentColor = colors.error),
            content = content,
        )
    }
}

/** What an empty list says, with the tab's own icon. */
@Composable
fun Empty(iconName: String, text: String) {
    Column(Modifier.fillMaxWidth().padding(vertical = 48.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Icon(icon(iconName), null, Modifier.size(32.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(12.dp))
        Text(
            text,
            Modifier.padding(horizontal = 32.dp),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
    }
}

/** Something the student should know about this page, with the one thing to do about it. */
@Composable
fun Banner(text: String, action: String? = null, error: Boolean = false, onDismiss: (() -> Unit)? = null, onAction: () -> Unit = {}) {
    val colors = MaterialTheme.colorScheme
    Group(Modifier.padding(vertical = 8.dp)) {
        Row(Modifier.padding(start = Gutter, end = Gutter, top = 14.dp, bottom = if (action == null) 14.dp else 0.dp)) {
            Icon(
                icon("alert"), null, Modifier.padding(top = 2.dp, end = 12.dp).size(18.dp),
                tint = if (error) colors.error else colors.onSurfaceVariant,
            )
            Text(text, style = MaterialTheme.typography.bodyMedium)
        }
        if (action != null) {
            Row(
                Modifier.padding(start = 34.dp, end = Gutter, bottom = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                LButton(action, onAction, kind = Kind.Quiet)
                if (onDismiss != null) LButton("Bỏ qua", onDismiss, kind = Kind.Quiet)
            }
        }
    }
}

/** Centred muted text, for the rare line that stands alone. */
@Composable
fun Note(text: String) = Text(
    text,
    Modifier.fillMaxWidth().padding(vertical = 12.dp),
    style = MaterialTheme.typography.bodySmall,
    color = MaterialTheme.colorScheme.onSurfaceVariant,
    textAlign = TextAlign.Center,
)
