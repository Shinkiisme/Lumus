package io.lumus.android

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.*
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.LessonInfo

enum class CalendarKind(val label: String) {
    Class("Học"), Due("Deadline"), Exam("Thi"), Personal("Việc riêng")
}

data class CalendarItem(val at: Long, val kind: CalendarKind, val key: String,
    val lesson: LessonInfo? = null, val exam: ExamRow? = null, val deadline: Deadline? = null, val google: GoogleEvent? = null)
fun visibleDays(day: LocalDate, month: Boolean): List<LocalDate> {
    val first = if (month) day.withDayOfMonth(1) else day
    val start = first.minusDays(first.dayOfWeek.value - 1L)
    val last = if (month) day.withDayOfMonth(day.lengthOfMonth()) else day
    val end = last.plusDays(7L - last.dayOfWeek.value)
    return List(java.time.temporal.ChronoUnit.DAYS.between(start, end).toInt() + 1) {
        start.plusDays(it.toLong())
    }
}
fun eventsByDay(items: List<CalendarItem>, zone: ZoneId): Map<LocalDate, List<CalendarItem>> =
    items.sortedBy { it.at }.groupBy { Instant.ofEpochSecond(it.at).atZone(zone).toLocalDate() }

fun calendarEvents(ui: UiState): Map<LocalDate, List<CalendarItem>> {
    val items = buildList {
        val today = LocalDate.now()
        for (event in ui.google.events) for (offset in -1L..35L) {
            val date = today.plusDays(offset)
            if (googleOn(event.start,event.end,date)) add(event.item(date))
        }
        for (day in ui.week) for (l in day.lessons) add(CalendarItem(l.start, CalendarKind.Class, l.name, lesson = l))
        for (e in ui.exams?.rows.orEmpty()) e.at?.let { add(CalendarItem(it, CalendarKind.Exam, e.key, exam = e)) }
        for (d in ui.agenda?.items.orEmpty() + ui.personal.mapNotNull(::asDeadline)) {
            add(CalendarItem(d.due, if (d.site == PERSONAL) CalendarKind.Personal else CalendarKind.Due, d.site + d.id, deadline = d))
        }
    }
    return eventsByDay(items, ZoneId.systemDefault())
}

fun markers(events: List<CalendarItem>) = CalendarKind.entries.filter { kind ->
    events.any { it.kind == kind && it.lesson?.off != true }
}

internal fun calendarDayDescription(
    date: LocalDate,
    count: Int,
    types: List<String>,
    isToday: Boolean,
): String = buildList {
    add(day(date))
    if (isToday) add("hôm nay")
    add(if (count == 0) "không có sự kiện" else "$count sự kiện: ${types.joinToString(", ")}")
}.joinToString(", ")

@Composable
internal fun CalendarMark(kind: CalendarKind) {
    val colors = MaterialTheme.colorScheme
    val mark = when (kind) {
        CalendarKind.Class -> Modifier.size(9.dp, 4.dp).background(colors.primary, RoundedCornerShape(2.dp))
        CalendarKind.Due -> Modifier.size(6.dp).rotate(45f).background(lumus.deadline)
        CalendarKind.Exam -> Modifier.size(7.dp).background(colors.error, RoundedCornerShape(1.dp))
        CalendarKind.Personal -> Modifier.size(4.dp, 8.dp).background(lumus.personal)
    }
    Box(mark)
}

@Composable
fun CalendarGrid(days: List<LocalDate>, selected: LocalDate, events: Map<LocalDate, List<CalendarItem>>, choose: (LocalDate) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val width = maxOf(maxWidth, 48.dp * 7)
        val state = rememberScrollState()
        ScrollFadeBox(state, color = MaterialTheme.colorScheme.surface, horizontal = true) {
            Column(Modifier.horizontalScroll(state).width(width)) {
                CalendarCells(days, selected, events, choose)
            }
        }
    }
    CalendarLegend()
}

@Composable
private fun CalendarCells(days: List<LocalDate>, selected: LocalDate, events: Map<LocalDate, List<CalendarItem>>, choose: (LocalDate) -> Unit) {
    val colors = MaterialTheme.colorScheme
    Row {
        for (label in listOf("T2", "T3", "T4", "T5", "T6", "T7", "CN")) {
            Box(Modifier.weight(1f), contentAlignment = Alignment.Center) { Muted(label, small = true) }
        }
    }
    val today = LocalDate.now()
    for (week in days.chunked(7)) Row {
        for (date in week) {
            val on = date == selected
            val entries = events[date].orEmpty()
            val types = entries.map { if (it.lesson?.off == true) "Nghỉ học" else it.kind.label }.distinct()
            val outOfMonth = days.size > 7 && date.month != selected.month
            val isToday = date == today
            val color = when {
                on -> colors.onPrimaryContainer
                isToday -> colors.primary
                outOfMonth -> colors.onSurfaceVariant
                else -> colors.onSurface
            }
            Column(Modifier.weight(1f).heightIn(min = 48.dp).clip(MaterialTheme.shapes.medium)
                .background(if (on) colors.primaryContainer else Color.Transparent)
                .then(if (isToday && !on) Modifier.border(1.5.dp, colors.primary.copy(alpha = 0.6f), MaterialTheme.shapes.medium) else Modifier)
                .selectable(on, onClick = { choose(date) })
                .semantics { contentDescription = calendarDayDescription(date, entries.size, types, isToday) },
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Text(
                    date.dayOfMonth.toString(),
                    color = color,
                    style = if (outOfMonth) MaterialTheme.typography.bodyMedium else MaterialTheme.typography.labelLarge,
                )
                Row(
                    Modifier.padding(top = 3.dp).height(9.dp),
                    horizontalArrangement = Arrangement.spacedBy(3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    markers(entries).forEach { CalendarMark(it) }
                }
            }
        }
    }
}

@Composable
internal fun CalendarLegend() {
    FlowRow(
        Modifier.fillMaxWidth().padding(vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterHorizontally),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for (kind in CalendarKind.entries) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CalendarMark(kind)
                Muted(kind.label, Modifier.padding(start = 6.dp), small = true)
            }
        }
    }
}
