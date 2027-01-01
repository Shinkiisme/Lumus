package io.lumus.android

import androidx.compose.foundation.ScrollState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.foundation.LocalIndication
import androidx.compose.ui.unit.offset
import androidx.compose.ui.layout.layout
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalView
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.plus
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

val Gutter = 16.dp

/** How far a pressed row's round ground reaches past its text; the row pads by this after the click. */
val RowPad = 12.dp

/** For a full-width row of a page: `.rowGround().clickable {}.padding(horizontal = RowPad)` keeps its text at [Edge]. */
fun Modifier.rowGround(): Modifier = padding(horizontal = Edge - RowPad).clip(RoundedCornerShape(RowPad))

/** The same for a row already inside the page margin: it widens into the margin instead of moving its text. */
fun Modifier.rowBleed(by: Dp = RowPad): Modifier = layout { measurable, constraints ->
    val pad = by.roundToPx()
    val placed = measurable.measure(constraints.offset(horizontal = 2 * pad))
    layout(placed.width - 2 * pad, placed.height) { placed.place(-pad, 0) }
}.clip(RoundedCornerShape(RowPad))

fun pagePadding() = PaddingValues(start = Gutter, end = Gutter, top = 8.dp, bottom = 32.dp)

/** ScrollState and LazyListState both expose their actual edges through ScrollableState. */
@Composable
fun ScrollFadeBox(
    state: ScrollableState,
    modifier: Modifier = Modifier,
    color: Color = MaterialTheme.colorScheme.background,
    horizontal: Boolean = false,
    fadeHeight: Dp = 32.dp,
    content: @Composable () -> Unit,
) {
    val start = animateFloatAsState(if (state.canScrollBackward) 1f else 0f, label = "start edge")
    val end = animateFloatAsState(if (state.canScrollForward) 1f else 0f, label = "end edge")
    Box(modifier, propagateMinConstraints = true) {
        content()
        Box(Modifier.matchParentSize()) {
            val clear = color.copy(alpha = 0f)
            if (horizontal) {
                val strip = Modifier.fillMaxHeight().width(18.dp)
                Box(strip.align(Alignment.CenterStart).graphicsLayer { alpha = start.value }
                    .background(Brush.horizontalGradient(listOf(color, clear))))
                Box(strip.align(Alignment.CenterEnd).graphicsLayer { alpha = end.value }
                    .background(Brush.horizontalGradient(listOf(clear, color))))
            } else {
                val strip = Modifier.fillMaxWidth().height(fadeHeight)
                Box(strip.align(Alignment.TopCenter).graphicsLayer { alpha = start.value }
                    .background(Brush.verticalGradient(listOf(color, clear))))
                Box(strip.align(Alignment.BottomCenter).graphicsLayer { alpha = end.value }
                    .background(Brush.verticalGradient(listOf(clear, color))))
            }
        }
    }
}

@Composable
private fun ReadableContent(contentPadding: PaddingValues, content: @Composable (PaddingValues) -> Unit) {
    BoxWithConstraints(propagateMinConstraints = true) {
        val extra = ((maxWidth - 640.dp) / 2).coerceAtLeast(0.dp)
        content(contentPadding + PaddingValues(horizontal = extra))
    }
}

@Composable
fun FadingList(
    modifier: Modifier = Modifier,
    state: LazyListState = rememberLazyListState(),
    contentPadding: PaddingValues = pagePadding(),
    verticalArrangement: Arrangement.Vertical = Arrangement.Top,
    color: Color = MaterialTheme.colorScheme.background,
    content: LazyListScope.() -> Unit,
) {
    ScrollFadeBox(state, modifier, color) {
        ReadableContent(contentPadding) { padding ->
            LazyColumn(Modifier.fillMaxWidth(), state, padding, verticalArrangement = verticalArrangement, content = content)
        }
    }
}

@Composable
fun FadingColumn(
    modifier: Modifier = Modifier,
    verticalArrangement: Arrangement.Vertical = Arrangement.Top,
    contentPadding: PaddingValues = pagePadding(),
    color: Color = MaterialTheme.colorScheme.background,
    state: ScrollState = rememberScrollState(),
    content: @Composable ColumnScope.() -> Unit,
) {
    ScrollFadeBox(state, modifier, color) {
        ReadableContent(contentPadding) { padding ->
            Column(Modifier.fillMaxWidth().verticalScroll(state).padding(padding),
                verticalArrangement = verticalArrangement, content = content)
        }
    }
}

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
    HorizontalDivider(modifier.padding(start = start), thickness = 1.dp, color = lumus.line)

/** The page's state in one muted sentence, right under the top bar. */
@Composable
fun Summary(text: String) = Muted(text, Modifier.padding(bottom = 4.dp), small = true)

@Composable
fun SectionHeader(text: String, action: String? = null, top: Dp = 20.dp, onAction: () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().padding(top = top, bottom = 6.dp).heightIn(min = 32.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
        if (action != null) {
            LinkButton(onAction, contentPadding = PaddingValues(horizontal = 8.dp)) { Text(action) }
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

@Composable
fun Group(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) =
    Column(modifier.fillMaxWidth(), content = content)

/** A [Group] of one row per item, split by hairlines. */
@Composable
fun <T> GroupOf(items: List<T>, modifier: Modifier = Modifier, row: @Composable (T) -> Unit) = Group(modifier) {
    items.forEach { row(it) }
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
    val touch = remember { MutableInteractionSource() }
    Row(
        Modifier.fillMaxWidth()
            .rowBleed()
            .then(
                when {
                    switchState != null && onClick != null ->
                        Modifier.toggleable(switchState, touch, LocalIndication.current, role = Role.Switch, onValueChange = { onClick() })
                    onClick != null -> Modifier.clickable(onClick = onClick)
                    else -> Modifier
                },
            )
            .heightIn(min = 56.dp)
            .padding(start = RowPad, end = if (trailing != null && switchState == null) 4.dp else RowPad, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) {
            leading()
            Spacer(Modifier.width(14.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(title, color = titleColor, style = lumusStyle(16.5f, 1.4f, -.014f, FontWeight.Medium))
            if (!sub.isNullOrEmpty()) Muted(sub.replace(" · ", ", "))
        }
        if (trailing != null) {
            Spacer(Modifier.width(8.dp))
            trailing()
        }
        if (switchState != null) {
            Spacer(Modifier.width(8.dp))
            Lever(switchState, enabled = onClick != null, touch = touch)
        }
        if (chevron) {
            Icon(icon("right"), null, Modifier.padding(start = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChoiceSheet(title: String, dismiss: () -> Unit, content: LazyListScope.() -> Unit) = LumusSheet(dismiss) {
    Text(title, Modifier.padding(horizontal = Gutter), style = MaterialTheme.typography.titleLarge)
    FadingList(color = MaterialTheme.colorScheme.surface, content = content)
}

@Composable
fun ChoiceRow(text: String, selected: Boolean, note: String? = null, count: String? = null, onClick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val reduced = LocalReducedMotion.current
    val ink by animateColorAsState(
        targetValue = if (selected) colors.primary else colors.onSurface,
        animationSpec = tween(fadeDuration(Motion.FastMs, reduced)),
        label = "choiceInk",
    )
    Row(
        Modifier.fillMaxWidth().rowBleed()
            .selectable(selected, role = Role.RadioButton, onClick = onClick)
            .heightIn(min = 52.dp).padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(text, color = ink)
            if (note != null) Muted(note, small = true)
        }
        if (count != null) Muted(count)
        LightDot(selected)
    }
}

/** Two or three ways to see something: a blue thread is pulled tight under the chosen one. With two, a tap anywhere changes to the other. */
@Composable
fun Segmented(options: List<String>, selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    val reduced = LocalReducedMotion.current
    val view = LocalView.current
    ThreadTrack(
        selectedIndex = selected.coerceIn(0, (options.size - 1).coerceAtLeast(0)),
        itemCount = options.size,
        modifier = modifier.fillMaxWidth(),
    ) { slot ->
        options.forEachIndexed { i, label ->
            val on = i == selected
            val interaction = remember(i) { MutableInteractionSource() }
            val textColor by animateColorAsState(
                targetValue = if (on) lumus.blue else colors.onSurfaceVariant,
                animationSpec = tween(fadeDuration(Motion.FastMs, reduced)),
                label = "segInk",
            )
            Box(
                slot(i)
                    .weight(if (options.size > 2) (label.length + 4).toFloat() else 1f)
                    .heightIn(min = 48.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .pressScale(interaction, 0.97f)
                    .selectable(
                        selected = on,
                        interactionSource = interaction,
                        indication = LocalIndication.current,
                        role = Role.Tab,
                        onClick = {
                            val next = if (on && options.size == 2) 1 - i else i
                            if (next != selected) performLightHaptic(view)
                            onSelect(next)
                        },
                    )
                    .padding(horizontal = 12.dp, vertical = 4.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    label,
                    style = if (on) MaterialTheme.typography.labelLarge else MaterialTheme.typography.bodyMedium,
                    color = textColor,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** One box for every field: the name small above the value, as on a course block. A blue thread is pulled along its foot while it is typed in. */
@Composable
internal fun FieldBox(
    label: String?,
    modifier: Modifier = Modifier,
    focused: Boolean = false,
    isError: Boolean = false,
    enabled: Boolean = true,
    supportingText: String? = null,
    trailing: (@Composable () -> Unit)? = null,
    field: @Composable () -> Unit,
) {
    val fill by animateColorAsState(
        if (isError) lumus.warn.copy(alpha = .10f).compositeOver(lumus.sheet) else lumus.soft,
        tween(fadeDuration(Motion.FastMs, LocalReducedMotion.current)), label = "field",
    )
    Column(modifier.fillMaxWidth()) {
        // No click handler here: it would swallow the tap that places the caret in the text.
        Row(
            Modifier.fillMaxWidth().alpha(if (enabled) 1f else .6f).clip(FieldShape).background(fill).typeThread(focused, if (isError) lumus.warn else null)
                .heightIn(min = if (label == null) 50.dp else 60.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f).padding(start = 16.dp, end = if (trailing == null) 16.dp else 4.dp, top = 9.dp, bottom = 9.dp)) {
                if (label != null) Text(
                    label, Modifier.padding(bottom = 1.dp), style = lumusStyle(12.5f, 1.4f, -.004f, FontWeight.Medium),
                    color = if (isError) lumus.warn else if (focused) lumus.blue else lumus.ink2,
                )
                field()
            }
            trailing?.invoke()
        }
        if (!supportingText.isNullOrBlank()) Text(
            supportingText, Modifier.padding(start = 16.dp, top = 5.dp),
            style = MaterialTheme.typography.bodySmall, color = if (isError) lumus.warn else lumus.ink2,
        )
    }
}

internal val FieldShape = RoundedCornerShape(16.dp)

/** What a field holds, a little heavier than its name. */
@Composable
internal fun fieldStyle() = lumusStyle(16.5f, 1.4f, -.014f, FontWeight.Medium)

@Composable
fun LumusTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    label: String? = null,
    placeholder: String? = null,
    supportingText: String? = null,
    isError: Boolean = false,
    enabled: Boolean = true,
    singleLine: Boolean = false,
    minLines: Int = 1,
    maxLines: Int = if (singleLine) 1 else Int.MAX_VALUE,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    trailing: (@Composable () -> Unit)? = null,
) {
    val colors = MaterialTheme.colorScheme
    val touch = remember { MutableInteractionSource() }
    val focused by touch.collectIsFocusedAsState()
    val resolvedMin = if (singleLine) 1 else minLines
    val resolvedMax = if (singleLine) 1 else maxLines
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier,
        enabled = enabled,
        singleLine = singleLine,
        minLines = resolvedMin,
        maxLines = resolvedMax,
        textStyle = fieldStyle().copy(color = lumus.ink),
        interactionSource = touch,
        cursorBrush = SolidColor(colors.primary),
        visualTransformation = visualTransformation,
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        decorationBox = { field ->
            FieldBox(label, Modifier, focused, isError, enabled, supportingText, trailing) {
                Box {
                    if (value.isEmpty() && !placeholder.isNullOrEmpty()) Text(
                        placeholder, style = MaterialTheme.typography.bodyLarge, color = lumus.ink2,
                        maxLines = resolvedMax, overflow = TextOverflow.Ellipsis,
                    )
                    field()
                }
            }
        },
    )
}

@Composable
fun LumusTextField(
    value: TextFieldValue,
    onValueChange: (TextFieldValue) -> Unit,
    modifier: Modifier = Modifier,
    label: String? = null,
    placeholder: String? = null,
    supportingText: String? = null,
    isError: Boolean = false,
    enabled: Boolean = true,
    singleLine: Boolean = false,
    minLines: Int = 1,
    maxLines: Int = if (singleLine) 1 else Int.MAX_VALUE,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    trailing: (@Composable () -> Unit)? = null,
) {
    val colors = MaterialTheme.colorScheme
    val touch = remember { MutableInteractionSource() }
    val focused by touch.collectIsFocusedAsState()
    val resolvedMin = if (singleLine) 1 else minLines
    val resolvedMax = if (singleLine) 1 else maxLines
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier,
        enabled = enabled,
        singleLine = singleLine,
        minLines = resolvedMin,
        maxLines = resolvedMax,
        textStyle = fieldStyle().copy(color = lumus.ink),
        interactionSource = touch,
        cursorBrush = SolidColor(colors.primary),
        visualTransformation = visualTransformation,
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        decorationBox = { field ->
            FieldBox(label, Modifier, focused, isError, enabled, supportingText, trailing) {
                Box {
                    if (value.text.isEmpty() && !placeholder.isNullOrEmpty()) Text(
                        placeholder, style = MaterialTheme.typography.bodyLarge, color = lumus.ink2,
                        maxLines = resolvedMax, overflow = TextOverflow.Ellipsis,
                    )
                    field()
                }
            }
        },
    )
}

@Composable
fun SearchField(ui: UiState, value: String, onChange: (String) -> Unit, placeholder: String, autoFocus: Boolean) {
    val voice = rememberVoice(ui, autoFocus) { onChange(it.trimEnd('.', '?', '!')) }
    val colors = MaterialTheme.colorScheme
    val focus = LocalFocusManager.current
    val requester = remember { FocusRequester() }
    var typing by remember { mutableStateOf(false) }
    LaunchedEffect(autoFocus) {
        if (autoFocus) requester.requestFocus()
    }
    BasicTextField(
        value = value,
        onValueChange = { voice?.cancel(); onChange(it) },
        modifier = Modifier.fillMaxWidth().focusRequester(requester).onFocusChanged { typing = it.isFocused },
        singleLine = true,
        textStyle = MaterialTheme.typography.bodyLarge.copy(color = colors.onSurface),
        cursorBrush = SolidColor(colors.primary),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { focus.clearFocus() }),
        decorationBox = { field ->
            Row(
                Modifier.fillMaxWidth().heightIn(min = 50.dp).clip(FieldShape).background(lumus.soft).typeThread(typing).padding(start = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(icon("search"), null, Modifier.size(20.dp), tint = colors.onSurfaceVariant)
                Spacer(Modifier.width(10.dp))
                Box(Modifier.weight(1f).padding(vertical = 8.dp)) {
                    if (value.isEmpty()) Text(if (voice?.listening == true) "Đang nghe…" else placeholder,
                        color = lumus.ink2, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
                if (voice != null && (voice.listening || value.isEmpty())) {
                    voice.button()
                } else if (value.isNotEmpty()) {
                    IconTap({ voice?.cancel(); onChange("") }) {
                        Icon(icon("close"), "Xoá tìm kiếm", Modifier.size(18.dp), tint = colors.onSurfaceVariant)
                    }
                } else {
                    Spacer(Modifier.width(14.dp))
                }
            }
        },
    )
}

enum class Kind { Primary, Tint, Quiet, Muted, Danger }

/** The side padding of a text button: `rowBleed(TextPad)` puts its words on the paragraph's edge. */
val TextPad = 10.dp

@Composable
fun LButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: Kind = Kind.Primary,
    leading: ImageVector? = null,
    enabled: Boolean = true,
) {
    val primary = kind == Kind.Primary
    ActionBlock(
        text, onClick, modifier,
        fill = when (kind) {
            Kind.Primary -> lumus.blue
            Kind.Tint -> lumus.soft
            else -> Color.Transparent
        },
        ink = when (kind) {
            Kind.Primary -> lumus.onBlue
            Kind.Danger -> lumus.warn
            Kind.Tint -> lumus.ink
            Kind.Muted -> lumus.ink2
            Kind.Quiet -> lumus.blue
        },
        height = if (primary) 54.dp else 48.dp,
        style = when {
            primary -> lumusStyle(16.5f, 1.4f, -.012f, FontWeight.SemiBold)
            kind == Kind.Muted -> MaterialTheme.typography.bodySmall
            else -> MaterialTheme.typography.labelLarge
        },
        side = if (primary || kind == Kind.Tint) 18.dp else TextPad,
        main = primary, leading = leading, enabled = enabled,
    )
}

/** What an empty list says. */
@Composable
fun Empty(text: String) {
    Column(Modifier.fillMaxWidth().padding(vertical = 48.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Text(
            text,
            Modifier.padding(horizontal = 32.dp),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
    }
}

/** Something the student should know about this page, with optional actions. */
@Composable
fun Banner(
    text: String,
    action: String? = null,
    error: Boolean = false,
    onDismiss: (() -> Unit)? = null,
    secondaryAction: (@Composable () -> Unit)? = null,
    onAction: () -> Unit = {},
) {
    val colors = MaterialTheme.colorScheme
    Group(Modifier.padding(vertical = 8.dp)) {
        Row(Modifier.padding(top = 14.dp, bottom = if (action == null) 14.dp else 0.dp)) {
            Icon(
                icon("alert"), null, Modifier.padding(top = 2.dp, end = 12.dp).size(18.dp),
                tint = if (error) colors.error else colors.onSurfaceVariant,
            )
            Text(text, style = MaterialTheme.typography.bodyMedium)
        }
        if (action != null) {
            androidx.compose.foundation.layout.FlowRow(
                Modifier.padding(start = 30.dp, bottom = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                LButton(action, onAction, kind = Kind.Quiet)
                secondaryAction?.invoke()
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
