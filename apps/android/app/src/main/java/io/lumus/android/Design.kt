package io.lumus.android

import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.zIndex
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

// The parts every screen is built from. A circle is something to hand in; the rest is plain text.

/** The side margin of a page. */
val Edge = 22.dp

/** An icon button of the header: 42 across to the eye, 48 to the finger. */
@Composable
fun HeaderAction(iconName: String, label: String, dot: Boolean = false, tint: Color = lumus.ink, size: Dp = 23.dp, onClick: () -> Unit) {
    Box(Modifier.size(42.dp), contentAlignment = Alignment.Center) {
        Box(
            Modifier.requiredSize(48.dp).clip(CircleShape).clickable(role = Role.Button, onClick = onClick)
                .semantics { contentDescription = label },
            contentAlignment = Alignment.Center,
        ) {
            Box(Modifier.size(42.dp), contentAlignment = Alignment.Center) {
                Icon(icon(iconName), null, Modifier.size(size), tint = tint)
                if (dot) Box(
                    Modifier.align(Alignment.TopEnd).padding(top = 7.dp, end = 7.dp).size(12.dp)
                        .background(lumus.sheet, CircleShape).padding(2.dp).background(lumus.blue, CircleShape),
                )
            }
        }
    }
}

/** Thông báo and Cài đặt, provided to every home tab so they sit in the same place. */
val LocalHomeActions = compositionLocalOf<@Composable () -> Unit> { {} }

/** Room at the end of a tab's list, so its last row can clear the Hỏi Lumus button. */
internal val AskRoom = 88.dp

/** Hỏi Lumus, floating over the end of every home tab. */
@Composable
internal fun AskButton(onClick: () -> Unit) {
    val dark = MaterialTheme.colorScheme.background.luminance() < 0.5f
    Box(
        Modifier
            .dropShadow(CircleShape, Shadow(radius = 18.dp, spread = (-4).dp, color = Color.Black.copy(alpha = if (dark) 0.6f else 0.2f), offset = DpOffset(0.dp, 6.dp)))
            .clip(CircleShape).background(lumus.nang).border(1.dp, lumus.line, CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .size(52.dp).semantics { contentDescription = "Hỏi Lumus" },
        contentAlignment = Alignment.Center,
    ) { Icon(icon("assistant"), null, Modifier.size(28.dp), tint = lumus.blue) }
}

/** A tab's title, with its own actions and at most one line under it. */
@Composable
fun ScreenHeader(title: String, subtitle: String? = null, actions: @Composable () -> Unit = {}) {
    Column(Modifier.fillMaxWidth().padding(start = Edge, end = 12.dp)) {
        Row(Modifier.fillMaxWidth().heightIn(min = 46.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).heightIn(min = 46.dp), verticalAlignment = Alignment.CenterVertically) {
                val style = MaterialTheme.typography.headlineLarge
                // Five actions on a narrow phone at large text: the title shrinks rather than wraps.
                Text(
                    wide(title, -0.03f, 0.09f), Modifier.semantics { heading() },
                    style = style, color = lumus.ink, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    autoSize = TextAutoSize.StepBased(minFontSize = 18.sp, maxFontSize = style.fontSize),
                )
                Spacer(Modifier.weight(1f).height(46.dp).domGap())
            }
            actions()
            LocalHomeActions.current()
        }
        if (subtitle != null) Text(subtitle, Modifier.offset(y = (-4).dp), style = MaterialTheme.typography.bodyLarge, color = lumus.ink2)
    }
}

/**
 * The one time marker: a dot, the time left, and a line to the end of the block it belongs to.
 * [progress], 0 to 1, is how much of the wait is behind; the mascot will stand there.
 */
@Composable
fun TimeMarker(text: String, progress: Float, modifier: Modifier = Modifier) {
    val blue = lumus.blue
    Row(
        modifier.zIndex(1f).fillMaxWidth().heightIn(min = 24.dp).semantics(mergeDescendants = true) {},
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(10.dp).background(blue, CircleShape))
        Spacer(Modifier.width(10.dp))
        Text(text, style = lumusStyle(17f, 1.4f, -0.022f, FontWeight.SemiBold), color = blue, maxLines = 2)
        Spacer(Modifier.width(14.dp))
        MarkerLine(progress, Modifier.weight(1f))
    }
}

@Composable
internal fun MarkerLine(progress: Float, modifier: Modifier) {
    val blue = lumus.blue
    val stage = LocalDom.current
    Box(modifier.height(2.dp).domLine(progress).drawWithCache {
        val path = Path()
        val stroke = Stroke(size.height, cap = StrokeCap.Round)
        onDrawBehind {
            val (bend, at) = stage?.bend ?: (0f to 0f)
            val y = size.height / 2
            path.reset()
            path.moveTo(y, y)
            path.quadraticTo(size.width * at, y + 2 * bend.dp.toPx(), size.width - y, y)
            drawPath(path, blue, style = stroke)
        }
    })
}

/**
 * The one tick circle. [course] colours it; null is a personal task. [onToggle] is null when the
 * state cannot be changed here, as for work Courses already holds.
 */
@Composable
fun TickCircle(description: String, course: Int?, done: Boolean = false, key: String? = null, onToggle: (() -> Unit)?) {
    val dark = lumus.dark
    val paint = remember(course, dark) { blockPaint(course, BlockKind.Normal, dark) }
    val interaction = remember { MutableInteractionSource() }
    // Takes 24dp of the row; the 48dp target spills around it.
    val stage = LocalDom.current
    val density = LocalDensity.current
    val centre = remember { arrayOf(Offset.Zero) }
    val fill = if (course == null) Color.Transparent else paint.tick
    val ring = if (course == null) lumus.ink3 else paint.tickRing
    Box(Modifier.size(24.dp).onGloballyPositioned {
        centre[0] = it.boundsInRoot().center / density.density
    }, contentAlignment = Alignment.Center) {
        var target = Modifier.requiredSize(48.dp).clip(CircleShape)
        target = if (onToggle == null) target.semantics { contentDescription = description }
        else target.clickable(interaction, ripple(), role = Role.Checkbox) {
            if (stage != null && key != null) stage.snack = Snack(key, centre[0], fill, ring, seconds(), done)
            onToggle()
        }
            .semantics { contentDescription = description; toggleableState = ToggleableState(done) }
        Box(target, contentAlignment = Alignment.Center) {
            when {
                done -> Box(Modifier.size(24.dp).background(lumus.blue, CircleShape), contentAlignment = Alignment.Center) {
                    Icon(icon("tick", width = 3f), null, Modifier.size(15.dp), tint = lumus.onBlue)
                }
                course == null -> Box(Modifier.size(24.dp).border(2.dp, lumus.ink3, CircleShape))
                else -> Box(Modifier.size(24.dp).background(paint.tick, CircleShape).border(2.dp, paint.tickRing, CircleShape))
            }
        }
    }
}

/** A row of work: the circle, the name over one quiet line, and the time at the end. */
@Composable
fun WorkLine(
    title: String,
    details: String,
    time: String,
    modifier: Modifier = Modifier,
    late: Boolean = false,
    faded: Boolean = false,
    onClick: (() -> Unit)? = null,
    tick: @Composable () -> Unit,
) {
    val stacked = LocalDensity.current.fontScale >= 1.5f
    @Composable fun Time() {
        if (time.isNotEmpty()) Text(
            time, style = lumusStyle(16.5f, 1.35f, -0.015f, FontWeight.SemiBold),
            color = if (late) lumus.warn else lumus.ink, textAlign = TextAlign.End,
        )
    }
    Row(
        modifier.fillMaxWidth().rowGround().then(if (onClick == null) Modifier else Modifier.clickable(onClick = onClick))
            .padding(horizontal = RowPad).heightIn(min = 66.dp).padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        tick()
        Column(Modifier.weight(1f)) {
            Text(
                wide(title, -0.02f), style = lumusStyle(16.5f, 1.35f, -0.02f, FontWeight.SemiBold),
                color = if (faded) lumus.ink2 else lumus.ink, maxLines = 2, overflow = TextOverflow.Ellipsis,
            )
            if (details.isNotEmpty()) Text(
                details, style = lumusStyle(14.5f, 1.45f, -0.006f), color = lumus.ink2,
                maxLines = 2, overflow = TextOverflow.Ellipsis,
            )
            if (stacked) Time()
        }
        if (!stacked) Time()
    }
}

/** A section's name, with at most one thing at its end. */
@Composable
fun SectionLine(text: String, color: Color = lumus.ink, trailing: @Composable () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(horizontal = Edge).heightIn(min = 36.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            wide(text, -0.024f, 0.09f), Modifier.weight(1f).semantics { heading() },
            style = lumusStyle(18f, 1.35f, -0.024f, FontWeight.SemiBold), color = color,
        )
        trailing()
    }
}

/** Thêm việc: the round blue plus. */
@Composable
fun RoundPlus(onClick: () -> Unit) {
    Box(Modifier.size(38.dp), contentAlignment = Alignment.Center) {
        Box(
            Modifier.requiredSize(48.dp).clip(CircleShape).clickable(role = Role.Button, onClick = onClick)
                .semantics { contentDescription = "Thêm việc" },
            contentAlignment = Alignment.Center,
        ) {
            Box(Modifier.size(38.dp).background(lumus.blue, CircleShape), contentAlignment = Alignment.Center) {
                Icon(icon("plus"), null, Modifier.size(21.dp), tint = lumus.onBlue)
            }
        }
    }
}

/** A pill button: blue for the one action, soft or bare for the rest. */
@Composable
fun Pill(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    primary: Boolean = false,
    height: Dp = 54.dp,
    bare: Color? = null,
    enabled: Boolean = true,
) {
    val ink = bare ?: if (primary) lumus.onBlue else lumus.ink
    val fill = if (bare != null) Color.Transparent else if (primary) lumus.blue else lumus.soft
    Box(
        modifier.alpha(if (enabled) 1f else .45f).heightIn(min = maxOf(height, 48.dp)).clip(CircleShape).clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.matchParentSize().padding(vertical = ((48.dp - height) / 2).coerceAtLeast(0.dp)).background(fill, CircleShape),
        )
        Text(
            text, Modifier.padding(horizontal = if (height < 50.dp) 17.dp else 24.dp, vertical = 8.dp),
            style = lumusStyle(if (height < 50.dp) 15f else 16.5f, 1.4f, -0.012f, FontWeight.SemiBold),
            color = ink, textAlign = TextAlign.Center,
        )
    }
}
