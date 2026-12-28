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
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.unit.TextUnit
import uniffi.lumus_core.DeadlineStatus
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
) = CappedFontScale(1.3f) {
    val blocks = remember(days, events) { days.map { events[it].orEmpty().mapNotNull(::blockFor) } }
    val hours = remember(blocks) { computeHourSpan(blocks.flatten()) }
    val slots = remember(blocks) { blocks.map(::layoutDay) }
    val scale = maxOf(1f, LocalDensity.current.fontScale)
    val gutter = (26.dp * scale).coerceAtMost(34.dp)
    val header = (62.dp * scale).coerceAtMost(76.dp)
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
                    val rule = lumus.divider
                    val tapSource = remember { MutableInteractionSource() }
                    Column(Modifier.weight(1f)) {
                        WeekDay(date, on, date == today, events[date].orEmpty(), header) { choose(date) }
                        Box(
                            Modifier.fillMaxWidth().height(topPad + gridHeight + bottomPad)
                                .clickable(interactionSource = tapSource, indication = null) { choose(date) }
                                .drawBehind {
                                    val px = 1.dp.toPx()
                                    for (hour in hours) {
                                        val y = ((hour - hours.first) * step.toPx()) + topPad.toPx()
                                        drawLine(rule, Offset(0f, y), Offset(size.width, y), px)
                                    }
                                },
                        ) {
                            BoxWithConstraints(Modifier.fillMaxWidth().height(topPad + gridHeight + bottomPad)) {
                                for (slot in slots[index]) {
                                    val width = maxWidth / slot.lanes
                                    val y = step * (slot.startMinute / 60f - hours.first) + topPad
                                    val rawLen = step * ((slot.endMinute - slot.startMinute) / 60f)
                                    val length = rawLen.coerceIn(18.dp, (topPad + gridHeight - y + bottomPad).coerceAtLeast(18.dp))
                                    val place = Modifier.offset(x = width * slot.lane, y = y).width(width)
                                    val event = slot.event
                                    if (event != null) LessonBlock(event, palette, length, place) { open(event) }
                                    else MoreBlock(slot.hidden, length, place) { choose(date) }
                                }
                            }
                            if (date == today && minute(now) in (hours.first * 60)..(hours.last * 60)) {
                                val y = step * (minute(now) / 60f - hours.first) + topPad
                                Box(Modifier.offset(y = y).fillMaxWidth().height(2.dp).background(MaterialTheme.colorScheme.primary))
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
    val open = events.count { it.deadline != null && it.deadline.status != DeadlineStatus.SUBMITTED }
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
        // Deadlines and personal tasks, quietly; classes and exams are blocks below.
        Text(
            if (open > 0) "$open bài" else " ",
            fontSize = 10.sp, lineHeight = 14.sp, color = lumus.secondary, maxLines = 1, softWrap = false,
        )
    }
}

/** What a third class at the same hour hides behind; the day's list has them all. */
@Composable
private fun MoreBlock(count: Int, length: Dp, modifier: Modifier, open: () -> Unit) {
    Box(
        modifier.height(length).padding(horizontal = 1.dp, vertical = 0.5.dp)
            .clip(RoundedCornerShape(6.dp)).background(lumus.well)
            .semantics { contentDescription = "Còn $count mục trùng giờ, mở danh sách ngày" }
            .clickable(role = Role.Button, onClick = open),
        contentAlignment = Alignment.Center,
    ) {
        Text("+$count", style = MaterialTheme.typography.labelMedium, color = lumus.ink, maxLines = 1, softWrap = false)
    }
}

/** A class hatched in its subject's colour, an exam flat in pale red; the sheet has the rest. */
@Composable
private fun LessonBlock(
    event: CalendarItem, palette: Map<String, Int>, length: Dp, modifier: Modifier, open: () -> Unit,
) {
    val off = event.lesson?.off == true
    val exam = event.exam != null
    val title = event.lesson?.name ?: event.exam?.name ?: return
    val code = remember(title) { abbrevCourseName(title) }
    val dark = lumus.dark
    val shade = blockPaint(subjectIndex(palette, title), BlockKind.Normal, dark)
    val ink = when {
        off -> lumus.secondary
        exam -> lumus.urgent.ink
        else -> shade.text
    }
    val time = clockText(event.at)
    val scale = LocalDensity.current.fontScale
    val interaction = remember { MutableInteractionSource() }
    val label = if (off) "Nghỉ" else if (exam) "Thi" else "Học"
    BoxWithConstraints(
        modifier.height(length).padding(horizontal = 1.dp, vertical = 0.5.dp)
            .pressScale(interaction, 0.96f)
            .then(
                when {
                    off -> Modifier.background(lumus.surface)
                    exam -> Modifier.clip(RoundedCornerShape(6.dp)).background(lumus.urgent.fill)
                    else -> Modifier.courseBlock(shade, BlockKind.Normal, 8.dp, Hatch(0.52f, 0.66f), dark)
                },
            )
            .semantics { contentDescription = "$label, $title, ${dueText(event.at)}" }
            .clickable(interactionSource = interaction, indication = LocalIndication.current, role = Role.Button, onClick = open)
            .padding(horizontal = 1.dp),
        contentAlignment = Alignment.Center,
    ) {
        // A shared column keeps only the abbreviation, shortened if it has to be.
        val roomy = maxWidth >= 30.dp * scale
        val measurer = rememberTextMeasurer()
        val style = MaterialTheme.typography.labelMedium.copy(
            color = ink, lineHeight = TextUnit.Unspecified,
            textDecoration = if (off) TextDecoration.LineThrough else null,
        )
        val room = constraints.maxWidth
        val (shown, size) = remember(code, room, style, scale) {
            fitLabel(code, listOf(12, 11, 10, 9)) { text, sp ->
                measurer.measure(text, style.copy(fontSize = sp.sp), softWrap = false, maxLines = 1).size.width <= room
            }
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
        if (exam && roomy && length >= 36.dp * scale) {
            Text("Thi", fontSize = 11.sp, lineHeight = 14.sp, color = ink, maxLines = 1, softWrap = false)
        }
        Text(shown, style = style, fontSize = size.sp, maxLines = 1, softWrap = false)
        if (roomy && length >= 44.dp * scale) {
            Text(
                time, fontSize = 10.sp, lineHeight = 14.sp,
                color = if (exam) ink else lumus.secondary, maxLines = 1, softWrap = false,
            )
        }
    }
    }
}
