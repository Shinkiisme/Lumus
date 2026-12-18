package io.lumus.android

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

private fun minute(at: Long) = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault()).toLocalTime().toSecondOfDay() / 60

private fun blockFor(event: CalendarItem): TimetableBlock? {
    if (event.lesson == null && event.exam == null) return null
    val start = minute(event.at)
    // Portal supplies no exam duration. Reserve one hour as on desktop.
    val end = event.lesson?.let { if (dayOf(it.end) > dayOf(it.start)) 1440 else minute(it.end) } ?: (start + 60)
    return TimetableBlock(start, end.coerceIn(start + 1, 1440), event)
}

@Composable
internal fun WeekTimetableGrid(
    days: List<LocalDate>,
    selected: LocalDate,
    events: Map<LocalDate, List<CalendarItem>>,
    palette: Map<String, Int>,
    now: Long,
    modifier: Modifier = Modifier,
    choose: (LocalDate) -> Unit,
    open: (CalendarItem) -> Unit,
) {
    val blocks = remember(days, events) { days.map { events[it].orEmpty().mapNotNull(::blockFor) } }
    val hours = remember(blocks) { computeHourSpan(blocks.flatten()) }
    val lanes = remember(blocks) { blocks.map(::assignLanes) }
    val scale = maxOf(1f, LocalDensity.current.fontScale)
    val gutter = (26.dp * scale).coerceAtMost(34.dp)
    val header = (54.dp * scale).coerceAtMost(64.dp)
    val topPad = 6.dp * scale
    val bottomPad = 14.dp * scale
    val hourCount = (hours.last - hours.first).coerceAtLeast(1)
    val today = dayOf(now)
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val step = if (constraints.hasBoundedHeight) {
            computeHourStepDp((maxHeight - header - topPad - bottomPad).value, hourCount).dp
        } else {
            36.dp * scale
        }
        val gridHeight = step * hourCount
        Row(Modifier.fillMaxWidth()) {
            Box(Modifier.width(gutter).height(header + topPad + gridHeight + bottomPad)) {
                for (hour in hours) {
                    val y = (header + topPad + step * (hour - hours.first) - 7.dp * scale).coerceAtLeast(header - 2.dp)
                    Text(
                        hour.toString().padStart(2, '0'),
                        Modifier.align(Alignment.TopCenter).offset(y = y),
                        style = MaterialTheme.typography.labelSmall,
                        fontSize = 10.sp,
                        maxLines = 1,
                        softWrap = false,
                        color = lumus.secondary,
                    )
                }
            }
            Row(Modifier.weight(1f)) {
                days.forEachIndexed { index, date ->
                    val on = date == selected
                    val reduced = LocalReducedMotion.current
                    val rule = lumus.divider
                    val dayBg by animateColorAsState(
                        targetValue = if (on) nextColor else Color.Transparent,
                        animationSpec = tween(fadeDuration(Motion.FastMs, reduced)),
                        label = "weekDayBg",
                    )
                    val tapSource = remember { MutableInteractionSource() }
                    Column(Modifier.weight(1f).background(dayBg)) {
                        WeekDay(date, on, date == today, events[date].orEmpty(), header) { choose(date) }
                        Box(
                            Modifier.fillMaxWidth().height(topPad + gridHeight + bottomPad)
                                .clickable(interactionSource = tapSource, indication = null) { choose(date) }
                                .drawBehind {
                                    val px = 1.dp.toPx()
                                    if (index > 0) {
                                        drawLine(rule, Offset(0f, topPad.toPx()), Offset(0f, (topPad + gridHeight).toPx()), px)
                                    }
                                    for (hour in hours) {
                                        val y = ((hour - hours.first) * step.toPx()) + topPad.toPx()
                                        drawLine(rule, Offset(0f, y), Offset(size.width, y), px)
                                    }
                                },
                        ) {
                            Row(Modifier.fillMaxWidth().height(topPad + gridHeight + bottomPad)) {
                                for (lane in lanes[index]) {
                                    Box(Modifier.weight(1f).fillMaxHeight()) {
                                        for (block in lane) {
                                            val y = step * (block.startMinute / 60f - hours.first) + topPad
                                            val rawLen = step * ((block.endMinute - block.startMinute) / 60f)
                                            val clamped = rawLen.coerceIn(18.dp, (topPad + gridHeight - y + bottomPad).coerceAtLeast(18.dp))
                                            LessonBlock(block.event, palette, clamped, Modifier.offset(y = y)) { open(block.event) }
                                        }
                                    }
                                }
                            }
                            if (date == today && minute(now) in (hours.first * 60)..(hours.last * 60)) {
                                val y = step * (minute(now) / 60f - hours.first) + topPad
                                Box(Modifier.offset(y = y).fillMaxWidth().height(1.5.dp).background(lumus.urgent.ink))
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun WeekDay(date: LocalDate, selected: Boolean, today: Boolean, events: List<CalendarItem>, height: Dp, choose: () -> Unit) {
    val types = events.map { if (it.lesson?.off == true) "Nghỉ học" else it.kind.label }.distinct()
    val reduced = LocalReducedMotion.current
    val dayInk by animateColorAsState(
        targetValue = if (selected) lumus.cobalt else lumus.secondary,
        animationSpec = tween(fadeDuration(Motion.FastMs, reduced)),
        label = "weekDayLabelInk",
    )
    val numBg by animateColorAsState(
        targetValue = if (selected) lumus.container else Color.Transparent,
        animationSpec = tween(fadeDuration(Motion.FastMs, reduced)),
        label = "weekDayNumBg",
    )
    val numInk by animateColorAsState(
        targetValue = if (today || selected) lumus.cobalt else lumus.ink,
        animationSpec = tween(fadeDuration(Motion.FastMs, reduced)),
        label = "weekDayNumInk",
    )
    Column(
        Modifier.fillMaxWidth().height(height).selectable(selected, role = Role.Tab, onClick = choose)
            .semantics { contentDescription = calendarDayDescription(date, events.size, types, today) },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
    ) {
        Text(
            if (date.dayOfWeek.value == 7) "CN" else "T${date.dayOfWeek.value + 1}",
            style = MaterialTheme.typography.labelSmall,
            maxLines = 1,
            softWrap = false,
            color = dayInk,
        )
        Box(
            Modifier.defaultMinSize(minWidth = 24.dp, minHeight = 20.dp)
                .then(if (today) Modifier.border(1.dp, lumus.cobalt, CircleShape) else Modifier)
                .background(numBg, CircleShape)
                .padding(horizontal = 4.dp, vertical = 1.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                date.dayOfMonth.toString(),
                style = MaterialTheme.typography.labelLarge,
                fontSize = 13.sp,
                maxLines = 1,
                softWrap = false,
                color = numInk,
            )
        }
        Row(Modifier.height(8.dp), horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.CenterVertically) {
            markers(events).forEach { CalendarMark(it) }
        }
    }
}

@Composable
private fun LessonBlock(
    event: CalendarItem, palette: Map<String, Int>, length: Dp, modifier: Modifier, open: () -> Unit,
) {
    val off = event.lesson?.off == true
    val exam = event.exam != null
    val title = event.lesson?.name ?: event.exam?.name ?: return
    val code = remember(title) { abbrevCourseName(title) }
    val accent = when {
        off -> lumus.tertiary
        exam -> lumus.urgent.ink
        else -> subjectAccent(palette, title, lumus.dark)
    }
    val fill = when {
        off -> lumus.surface
        exam -> lumus.urgent.fill
        else -> accent.copy(alpha = if (lumus.dark) 0.16f else 0.11f).compositeOver(lumus.surface)
    }
    val ink = when {
        off -> lumus.secondary
        exam -> lumus.urgent.ink
        else -> lumus.ink
    }
    val label = when {
        off -> "Nghỉ"
        exam -> "Thi"
        else -> "Học"
    }
    val time = clockText(event.at)
    val shape = MaterialTheme.shapes.extraSmall
    val scale = LocalDensity.current.fontScale
    val interaction = remember { MutableInteractionSource() }
    Column(
        modifier.fillMaxWidth().height(length)
            .pressScale(interaction, 0.96f)
            .semantics { contentDescription = "$label, $title, ${dueText(event.at)}" }
            .clickable(interactionSource = interaction, indication = LocalIndication.current, role = Role.Button, onClick = open)
            .padding(0.5.dp).clip(shape).background(fill).border(1.dp, accent, shape).padding(horizontal = 2.dp, vertical = 1.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        if (exam && length >= 36.dp * scale) {
            Text("Thi", style = MaterialTheme.typography.labelSmall, fontSize = 9.sp, color = ink, maxLines = 1, softWrap = false)
        }
        Text(
            if (exam && length < 36.dp * scale) "Thi $code" else code,
            style = MaterialTheme.typography.labelMedium,
            fontSize = 11.sp,
            color = ink,
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Ellipsis,
            textDecoration = if (off) TextDecoration.LineThrough else null,
        )
        if (length >= 44.dp * scale) {
            Text(
                time,
                style = MaterialTheme.typography.labelSmall,
                fontSize = 9.sp,
                fontWeight = FontWeight.Normal,
                color = if (exam) ink else lumus.secondary,
                maxLines = 1,
                softWrap = false,
                overflow = TextOverflow.Clip,
            )
        }
    }
}
