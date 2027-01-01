package io.lumus.android

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.lumus_core.DeadlineStatus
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

/** What each day holds. Cancelled classes are left out unless asked for. */
fun calendarEvents(ui: UiState, showOff: Boolean = false): Map<LocalDate, List<CalendarItem>> {
    val items = buildList {
        val today = LocalDate.now()
        for (event in ui.google.events) for (offset in -1L..35L) {
            val date = today.plusDays(offset)
            if (googleOn(event.start,event.end,date)) add(event.item(date))
        }
        for (day in ui.week) for (l in day.lessons) if (!l.off || showOff) add(CalendarItem(l.start, CalendarKind.Class, l.name, lesson = l))
        for (e in ui.exams?.rows.orEmpty()) e.at?.let { add(CalendarItem(it, CalendarKind.Exam, e.key, exam = e)) }
        for (item in ui.agenda?.items.orEmpty() + ui.personal.mapNotNull(::asDeadline)) {
            val d = if (item.completionKey() in ui.completed) item.copy(status = DeadlineStatus.SUBMITTED) else item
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

/** What a day's cell says under its number: an exam, else the open work, else a dot for anything on. */
fun calendarNote(events: List<CalendarItem>): String {
    val kinds = markers(events)
    val open = events.count { it.deadline != null && it.deadline.status != DeadlineStatus.SUBMITTED }
    return when {
        CalendarKind.Exam in kinds -> "Thi"
        open > 0 -> "$open bài"
        kinds.any { it == CalendarKind.Class || it == CalendarKind.Personal } -> "•"
        else -> ""
    }
}

@Composable
fun CalendarGrid(days: List<LocalDate>, selected: LocalDate?, events: Map<LocalDate, List<CalendarItem>>, month: LocalDate, choose: (LocalDate) -> Unit) =
    CappedFontScale(1.3f) {
        val colors = MaterialTheme.colorScheme
        val today = LocalDate.now()
        Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp)) {
            Row {
                for (label in listOf("T2", "T3", "T4", "T5", "T6", "T7", "CN")) {
                    Box(Modifier.weight(1f), contentAlignment = Alignment.Center) { Muted(label, small = true) }
                }
            }
            for (week in days.chunked(7)) Row {
                for (date in week) {
                    val on = date == selected
                    val entries = events[date].orEmpty()
                    val types = entries.map { if (it.lesson?.off == true) "Nghỉ học" else it.kind.label }.distinct()
                    val outOfMonth = days.size > 7 && date.month != month.month
                    val isToday = date == today
                    val note = calendarNote(entries)
                    Column(
                        Modifier.weight(1f).heightIn(min = 48.dp).clip(MaterialTheme.shapes.medium)
                            .selectable(on, onClick = { choose(date) })
                            .semantics { contentDescription = calendarDayDescription(date, entries.size, types, isToday) },
                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
                    ) {
                        Box(Modifier.size(46.dp, 28.dp).then(if (on) Modifier.background(lumus.blue, RoundedCornerShape(10.dp)) else Modifier), contentAlignment = Alignment.Center) {
                            Text(
                                date.dayOfMonth.toString(),
                                color = if (on) lumus.onBlue else if (isToday) colors.primary else if (outOfMonth) colors.onSurfaceVariant else colors.onSurface,
                                style = if (isToday || on) MaterialTheme.typography.labelLarge else MaterialTheme.typography.bodyMedium,
                            )
                        }
                        Text(
                            note.ifEmpty { " " },
                            fontWeight = if (note == "Thi") androidx.compose.ui.text.font.FontWeight.SemiBold else null,
                            fontSize = 11.sp, lineHeight = 14.sp, maxLines = 1, softWrap = false,
                            color = if (note == "Thi") colors.onSurface else colors.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }
