package io.lumus.android

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
    choose: (LocalDate) -> Unit,
    open: (CalendarItem) -> Unit,
) {
    val blocks = remember(days, events) { days.map { events[it].orEmpty().mapNotNull(::blockFor) } }
    val hours = remember(blocks) { computeHourSpan(blocks.flatten()) }
    val lanes = remember(blocks) { blocks.map(::assignLanes) }
    val density = LocalDensity.current
    val scale = maxOf(1f, density.fontScale)
    val header = 68.dp * scale
    val gutter = 28.dp * scale
    val step = 48.dp * scale
    val height = step * (hours.last - hours.first)
    val today = dayOf(now)
    val scroll = rememberScrollState()
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val viewport = maxWidth - gutter
        val widths = lanes.map { maxOf(viewport / 7, 48.dp * scale * maxOf(1, it.size)) }
        // Keep the gutter fixed and reveal the selected day on narrow screens.
        LaunchedEffect(selected, widths) {
            val index = days.indexOf(selected)
            if (index !in widths.indices) return@LaunchedEffect
            val left = widths.take(index).fold(0.dp) { a, b -> a + b }
            val right = left + widths[index]
            with(density) {
                val target = scroll.value.coerceIn((right - viewport).roundToPx().coerceAtMost(left.roundToPx()), left.roundToPx())
                scroll.scrollTo(target)
            }
        }
        Row {
            Box(Modifier.width(gutter).height(header + height + 24.dp * scale)) {
                for (hour in hours) {
                    Text(hour.toString().padStart(2, '0'),
                        Modifier.align(Alignment.TopCenter).offset(y = header + step * (hour - hours.first) + 4.dp * scale),
                        style = MaterialTheme.typography.labelSmall, color = lumus.secondary)
                }
            }
            Row(Modifier.horizontalScroll(scroll)) {
                days.forEachIndexed { index, date ->
                    val on = date == selected
                    Column(Modifier.width(widths[index]).background(if (on) nextColor else Color.Transparent)) {
                        WeekDay(date, on, date == today, events[date].orEmpty(), header) { choose(date) }
                        val rule = lumus.divider
                        Box(Modifier.fillMaxWidth().height(height + 24.dp * scale).drawBehind {
                            for (hour in hours) {
                                val y = ((hour - hours.first) * step.toPx()) + 12.dp.toPx() * scale
                                drawLine(rule, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
                            }
                        }) {
                            Row {
                                for (lane in lanes[index]) {
                                    Box(Modifier.weight(1f).height(height + 24.dp * scale)) {
                                        for (block in lane) {
                                            val y = step * (block.startMinute / 60f - hours.first) + 12.dp * scale
                                            val length = step * ((block.endMinute - block.startMinute) / 60f)
                                            LessonBlock(block.event, palette, length, Modifier.offset(y = y)) { open(block.event) }
                                        }
                                    }
                                }
                            }
                            if (date == today && minute(now) in (hours.first * 60)..(hours.last * 60)) {
                                val y = step * (minute(now) / 60f - hours.first) + 12.dp * scale
                                Box(Modifier.offset(y = y).fillMaxWidth().height(1.5.dp).background(lumus.urgent.ink))
                            }
                        }
                    }
                }
            }
        }
    }
    CalendarLegend()
}

@Composable
private fun WeekDay(date: LocalDate, selected: Boolean, today: Boolean, events: List<CalendarItem>, height: Dp, choose: () -> Unit) {
    val types = events.map { if (it.lesson?.off == true) "Nghỉ học" else it.kind.label }.distinct()
    Column(
        Modifier.fillMaxWidth().height(height).selectable(selected, role = Role.Tab, onClick = choose)
            .semantics { contentDescription = calendarDayDescription(date, events.size, types, today) },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
    ) {
        Text(if (date.dayOfWeek.value == 7) "CN" else "T${date.dayOfWeek.value + 1}",
            style = MaterialTheme.typography.labelSmall, color = if (selected) lumus.cobalt else lumus.secondary)
        Text(date.dayOfMonth.toString(),
            Modifier.then(if (today) Modifier.border(1.dp, lumus.cobalt, CircleShape) else Modifier)
                .background(if (selected) lumus.container else Color.Transparent, CircleShape)
                .padding(horizontal = 7.dp, vertical = 2.dp),
            style = MaterialTheme.typography.labelLarge, color = if (today || selected) lumus.cobalt else lumus.ink)
        Row(Modifier.height(9.dp), horizontalArrangement = Arrangement.spacedBy(3.dp), verticalAlignment = Alignment.CenterVertically) {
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
    Column(
        modifier.fillMaxWidth().height(maxOf(48.dp, length))
            .semantics { contentDescription = "$label, $title, ${dueText(event.at)}" }
            .clickable(role = Role.Button, onClick = open)
            .padding(1.dp).clip(shape).background(fill).border(1.dp, accent, shape).padding(2.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        if (exam) Text("Thi", style = MaterialTheme.typography.labelSmall, color = ink)
        Text(
            code,
            style = MaterialTheme.typography.labelMedium,
            color = ink,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textDecoration = if (off) TextDecoration.LineThrough else null,
        )
        if (length >= 64.dp * LocalDensity.current.fontScale) {
            Text(
                time,
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.Normal,
                color = if (exam) ink else lumus.secondary,
                maxLines = 1,
                softWrap = false,
            )
        }
    }
}
