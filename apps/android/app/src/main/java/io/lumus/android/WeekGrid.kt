package io.lumus.android

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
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
    days: List<LocalDate>, selected: LocalDate, events: Map<LocalDate, List<CalendarItem>>,
    palette: Map<String, Int>, now: Long, twoCampuses: Boolean,
    choose: (LocalDate) -> Unit, open: (CalendarItem) -> Unit, more: () -> Unit,
) = Column {
    val today = dayOf(now)
    CappedFontScale(1.3f) {
        Row(Modifier.padding(horizontal = 14.dp)) {
            for (date in days) {
                val on = date == selected
                val rows = events[date].orEmpty()
                val kinds = rows.map { if (it.lesson?.off == true) "Nghỉ học" else it.kind.label }.distinct()
                val label = if (date.dayOfWeek.value == 7) "CN" else "T${date.dayOfWeek.value + 1}"
                Column(
                    Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).selectable(on) { choose(date) },
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Muted(label, small = true)
                    Spacer(Modifier.height(3.dp))
                    Box(
                        Modifier.size(40.dp).then(if (on) Modifier.background(lumus.blue, CircleShape) else Modifier),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(date.dayOfMonth.toString(), Modifier.clearAndSetSemantics {
                            contentDescription = calendarDayDescription(date, rows.size, kinds, date == today)
                        }, color = if (on) lumus.onBlue else lumus.ink, style = lumusStyle(18f, 1.2f, -0.02f, FontWeight.SemiBold))
                    }
                    Spacer(Modifier.height(4.dp))
                    Box(Modifier.size(5.dp).then(if (!on && kinds.isNotEmpty()) Modifier.background(lumus.ink3, CircleShape) else Modifier))
                }
            }
        }
    }
    val blocks = remember(events, selected) { events[selected].orEmpty().mapNotNull(::blockFor) }
    if (blocks.isEmpty()) return@Column
    val slots = remember(blocks) { layoutDay(blocks) }
    val first = blocks.minOf { it.startMinute }
    val last = blocks.maxOf { it.endMinute }
    val current = minute(now).takeIf { today == selected && it in first - 60..last }
    val start = minOf(first, current ?: first) - 18
    val scale = LocalDensity.current.fontScale.coerceAtLeast(1f)
    val step = 56.dp * scale
    val gutter = 62.dp * scale.coerceAtMost(1.5f)
    fun y(m: Int) = step * ((m - start) / 60f)
    val lead = blocks.firstOrNull { it.endMinute > minute(now) && selected == today && it.event.lesson?.off == false }
    BoxWithConstraints(Modifier.padding(horizontal = Edge).padding(top = 16.dp).fillMaxWidth().height(y(last))) {
        for (slot in slots) {
            val event = slot.event
            val w = (maxWidth - gutter) / slot.lanes
            val h = (y(slot.endMinute) - y(slot.startMinute) - 4.dp).coerceAtLeast(24.dp)
            val place = Modifier.offset(gutter + w * slot.lane, y(slot.startMinute)).width(w - if (slot.lanes > 1) 3.dp else 0.dp).height(h)
            if (event == null) {
                Box(place.clickable(onClickLabel = "Xem lịch ngày", onClick = more), contentAlignment = Alignment.Center) {
                    Text("+${slot.hidden}", color = lumus.blue)
                }
                continue
            }
            if (slot.lane == 0) Text(clockText(event.at), Modifier.offset(y = y(slot.startMinute)), color = lumus.ink2, style = lumusStyle(14f, 1.4f, -0.006f))
            val lesson = event.lesson
            val title = lesson?.name ?: event.exam!!.name
            val (room, campus) = splitRoom(lesson?.room ?: event.exam!!.place)
            val kind = when {
                lesson?.off == true || selected < today || selected == today && slot.endMinute <= minute(now) -> BlockKind.Finished
                event.exam != null -> BlockKind.Exam
                event == lead?.event -> BlockKind.Next
                else -> BlockKind.Normal
            }
            val compact = h < 108.dp * scale
            val narrow = w < 210.dp
            val name = when {
                event.exam != null -> "Thi $title"
                lesson?.off == true -> "Nghỉ $title"
                else -> title
            }
            val until = lesson?.let { "đến ${clockText(it.end)}" }.orEmpty()
            val details = listOfNotNull(until.ifBlank { null }, campus?.takeIf { twoCampuses }, lesson?.note?.ifBlank { null }, MINE.takeIf { lesson?.mine == true }).joinToString(", ")
            CourseBlock(subjectIndex(palette, title), kind, 16.dp, if (narrow) Hatch(.6f, .66f) else Hatch(.47f, .74f),
                place, { open(event) }) {
                // Too short for two lines: the name first, the room after it.
                if (h < 72.dp * scale) Row(Modifier.fillMaxSize().padding(horizontal = if (narrow) 10.dp else 17.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(11.dp)) {
                    Text(wide(name, -.024f), Modifier.weight(1f), style = lumusStyle(16f, 1.24f, -.024f, FontWeight.SemiBold),
                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (room.isNotEmpty()) Text(room, style = lumusStyle(16f, 1.2f, -.02f, FontWeight.SemiBold), maxLines = 1)
                } else Column(Modifier.fillMaxSize().padding(horizontal = if (narrow) 10.dp else 17.dp, vertical = if (compact) 7.dp else 11.dp),
                    verticalArrangement = Arrangement.SpaceBetween) {
                    Column(Modifier.weight(1f)) {
                        Text(wide(name, -.024f), style = lumusStyle(17.5f, 1.24f, -.024f, FontWeight.SemiBold),
                            maxLines = if (compact) 1 else 2, overflow = TextOverflow.Ellipsis)
                        if (!compact && details.isNotEmpty()) Text(details.replaceFirstChar(Char::uppercaseChar), Modifier.alpha(.86f),
                            style = lumusStyle(14.5f, 1.45f, -.008f), maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(11.dp)) {
                        if (room.isNotEmpty()) Text(room, style = lumusStyle(25f, 1.2f, -.035f, FontWeight.SemiBold), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        if (compact && details.isNotEmpty()) Text(details, Modifier.alpha(.86f), style = lumusStyle(14.5f, 1.45f, -.008f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
        if (current != null) {
            val line = y(current)
            if (blocks.none { kotlin.math.abs(it.startMinute - current) < 20 }) {
                Text(clockText(now), Modifier.offset(y = line - 10.dp * scale), color = lumus.blue, style = lumusStyle(14f, 1.4f, -.01f, FontWeight.SemiBold))
            }
            val progress = lead?.event?.lesson?.let { classMarker(it.start, it.end, now).progress } ?: 0f
            MarkerLine(progress, Modifier.padding(start = gutter).offset(y = line).fillMaxWidth())
            Box(Modifier.offset(gutter - 5.dp, line - 4.dp).size(10.dp).background(lumus.blue, CircleShape))
        }
    }
}
