package io.lumus.android

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import uniffi.lumus_core.ChangeAction
import uniffi.lumus_core.ChangeInfo
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.LessonInfo

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TodayTab(
    ui: UiState,
    modifier: Modifier,
    model: LumusModel,
    list: LazyListState,
    picked: Long?,
    onPick: (Long?) -> Unit,
) {
    val now = now()
    val today = dayOf(now)
    val date = shownDay(picked, today)
    val isToday = date == today
    val tomorrow = today.plusDays(1)
    var showDone by rememberSaveable { mutableStateOf(false) }
    var openLesson by remember(date) { mutableStateOf<String?>(null) }

    val all = remember(ui.agenda, ui.personal, ui.completed, now) { allDeadlines(ui, now) }
    val exams = remember(ui.exams) { ui.exams?.rows.orEmpty().filter { it.at != null } }
    fun examsOn(d: LocalDate) = exams.filter { dayOf(it.at!!) == d }
    fun allLessons(d: LocalDate) = ui.lessonsAhead.firstOrNull { it.date == d.toString() }?.lessons.orEmpty()
    // A lesson the student ticked off moves to Đã xong.
    fun lessonsOn(d: LocalDate) = allLessons(d).filter { it.completionKey() !in ui.completed }

    val lessons = remember(ui.lessonsAhead, ui.completed, date) { lessonsOn(date) }
    val due = remember(all, date, now) { dueOn(all, date, now) }
    val events = remember(ui.google.events, date) { ui.google.events.filter { googleOn(it.start, it.end, date) } }
    val timed = events.filter { it.start.length > 10 && it.start.take(10) == date.toString() }
    val entries = remember(lessons, due, exams, timed, date) {
        timeline(lessons, due, examsOn(date), timed.map {
            DayEntry.Event(it, LocalDateTime.parse(it.start).atZone(ZoneId.systemDefault()).toEpochSecond())
        })
    }
    val allDay = events - timed.toSet()
    val keys = remember(entries) { entryKeys(entries) }
    val nowAt = if (isToday) nowIndex(entries.map { it.at }, now) else -1
    val nearest = remember(all, now) { nearestDeadline(all, now) }
    val palette = rememberPalette(ui)
    val attached = remember(lessons, ui.changes, date) {
        lessons.mapNotNull { l -> changeFor(l, date, ui.changes)?.let { l.completionKey() to it } }.toMap()
    }
    val loose = ui.changes - attached.values.toSet()

    val week = remember(all, exams, today) {
        weekAhead(all.filter { it.status != DeadlineStatus.SUBMITTED }, exams, today)
    }
    // The nearest assignment keeps its buttons on the page even when it is not due today.
    val ahead = remember(week, nearest, today, now) {
        val shownToday = dueOn(all, today, now)
        val first = nearest?.takeIf { n -> shownToday.none { it.site == n.site && it.id == n.id } }
            ?.let { AheadRow(it.due, it, null, 0) }
        listOfNotNull(first) + week.filterNot { row -> row.deadline != null && row.deadline.site == first?.deadline?.site && row.deadline.id == first?.deadline?.id }
    }

    val finished = all.filter { it.status == DeadlineStatus.SUBMITTED }
    val ended = ui.lessonsAhead.flatMap { it.lessons }.filter { it.completionKey() in ui.completed }
    val since = now - 86_400
    val recent = remember(ui.inbox, ui.deleting, since) {
        val firstDay = dayOf(since)
        shownNotices(ui.inbox.items, ui.deleting).filter {
            it.at >= since && it !in ui.inbox.read && it.schoolDate()?.isBefore(firstDay) != true
        }.take(3)
    }
    // Free time is only claimed when every calendar source has answered.
    val calendarUnsure = ui.googleBusy || ui.examsLoading || ui.portalPhase != PortalPhase.Idle ||
        ui.googleError.isNotEmpty() || ui.google.error.isNotEmpty() || ui.exams?.retry == true
    val gaps = if (!ui.hasTimetable || calendarUnsure || (lessons.all { it.off } && examsOn(date).isEmpty())) emptyMap() else {
        fun local(s: String) = LocalDateTime.parse(s.take(19)).atZone(ZoneId.systemDefault()).toEpochSecond()
        freeGaps(
            lessons.filter { !it.off }.map { Busy(it.start, it.end) } +
                due.map { Busy(it.due, it.due) } +
                examsOn(date).map { Busy(it.at!!, null) } +
                events.filter { it.start.length > 10 }.map { Busy(local(it.start), local(it.end)) },
            if (isToday) now else null,
        ).associateBy { it.until }
    }
    val empty = entries.isEmpty() && allDay.isEmpty()
    val noData = empty && !ui.hasDeadlineSource && !ui.hasTimetable

    openLesson?.let { key ->
        lessons.firstOrNull { it.completionKey() == key }?.let { l ->
            LessonSheet(l, date, now, attached[key], ui.applying, model) { openLesson = null }
        }
    }

    PullToRefreshBox(
        isRefreshing = ui.loading || ui.classroomBusy,
        onRefresh = { model.refresh(); model.loadExams(false) },
        modifier = modifier,
    ) {
        // Room under the last row for the Thêm việc button.
        LazyColumn(Modifier.fillMaxSize().page(), list, PaddingValues(bottom = 96.dp)) {
            item(key = "strip") {
                WeekStrip(today, date, { d ->
                    DayNote(
                        dayMarker(examsOn(d).size, dueOn(all, d, now).size, allLessons(d)),
                        examsOn(d).isNotEmpty(),
                    )
                }) { onPick(if (it == today) null else it.toEpochDay()) }
            }
            if (!isToday) item(key = "back") {
                TextButton({ onPick(null) }, Modifier.padding(start = 8.dp)) { Text("Về hôm nay") }
            }
            if (isToday) item(key = "remind") { ReminderOffer(ui, model, Modifier.padding(horizontal = Edge).padding(top = 14.dp)) }
            if (isToday) item(key = "suggestion") { Suggestion(ui, model, signInShownBelow = noData) }
            if (isToday) items(loose, key = { "change-" + it.id }) { ChangeRow(it, ui.applying, model, Modifier.animateItem()) }
            items(allDay, key = { "all-" + it.key }) { event -> EventRow(event, "Cả ngày", model) }

            if (empty) item(key = "empty") {
                Column(Modifier.padding(horizontal = Edge, vertical = 24.dp)) {
                    val loading = ui.connectingSites.isNotEmpty() || ui.agenda == null && ui.loading
                    val off = ui.sites.isNotEmpty() && ui.sites.none { it.enabled } && !ui.hasTimetable
                    Text(
                        when {
                            loading -> "Đang tải deadline…"
                            off -> deadlinesEmptyText(ui.sites, false)
                            else -> emptyDayText(ui.hasDeadlineSource, ui.hasTimetable, isToday)
                        },
                        style = MaterialTheme.typography.bodyLarge,
                    )
                    if (loading) LinearProgressIndicator(Modifier.fillMaxWidth().padding(top = 12.dp))
                    else if (noData && !off) Column(Modifier.padding(top = 4.dp)) { SignInLines(ui, model) { null } }
                }
            }
            if (!empty) item(key = "gap") { Spacer(Modifier.height(10.dp)) }
            itemsIndexed(entries, key = { i, _ -> keys[i] }) { i, entry ->
                Column(Modifier.animateItem()) {
                    // Items starting together share one gap, shown above the first of them.
                    val gap = gaps[entry.at]?.takeIf { i == 0 || entries[i - 1].at != entry.at }
                    if (i == nowAt) NowLine(now)
                    // Lines part rows of text; lesson blocks and free time already stand apart.
                    else if (gap == null && i > 0 && entry !is DayEntry.Lesson && entries[i - 1] !is DayEntry.Lesson) ContentHairline()
                    if (gap != null) GapRow(gap)
                    when (entry) {
                        is DayEntry.Lesson -> LessonEntry(entry.lesson, now, lessons, palette) { openLesson = entry.lesson.completionKey() }
                        is DayEntry.Due -> DueEntry(entry.deadline, ui, model, now, isToday, entry.deadline == nearest)
                        is DayEntry.Exam -> ExamEntry(entry.exam, clockText(entry.at), model)
                        is DayEntry.Event -> EventRow(entry.event, entry.event.start.substring(11, 16), model)
                    }
                }
            }
            if (nowAt >= 0 && nowAt == entries.size && !empty) item(key = "now-last") { NowLine(now) }

            if (isToday) {
                val next = lessonsOn(tomorrow)
                val spelled = listsTomorrow(lessons, next, now)
                val classes = if (spelled) 0 else next.count { !it.off }
                val tasks = dueOn(all, tomorrow, now).size
                val tests = examsOn(tomorrow).size
                val summary = listOfNotNull(
                    "$classes buổi học".takeIf { classes > 0 },
                    "$tasks bài".takeIf { tasks > 0 },
                    "$tests ca thi".takeIf { tests > 0 },
                )
                if (spelled || summary.isNotEmpty()) item(key = "tomorrow") {
                    Divider()
                    Tomorrow(if (spelled) next else emptyList(), summary.joinToString(", ")) { onPick(tomorrow.toEpochDay()) }
                }
                if (ahead.isNotEmpty()) {
                    item(key = "ahead") {
                        Divider()
                        SectionTitle(aheadHeading(empty, week), "Tất cả") {
                            if (ahead.all { it.exam != null }) model.openExams() else model.selectTab(Tab.DEADLINES)
                        }
                    }
                    items(ahead, key = { "ahead-" + (it.exam?.key ?: "${it.deadline!!.site}-${it.deadline.id}") }) { row ->
                        val exam = row.exam
                        if (exam != null) ExamEntry(exam, shortDate(dayOf(row.at)), model, clockText(row.at))
                        else DueEntry(row.deadline!!, ui, model, now, false, row.deadline == nearest, shortDate(dayOf(row.at)))
                    }
                }
            }

            if (finished.isNotEmpty() || ended.isNotEmpty()) completed(finished, ended, showDone, ui, model) { showDone = !showDone }

            if (isToday && recent.isNotEmpty()) {
                item(key = "notices") {
                    Divider()
                    SectionTitle("Thông báo gần đây", "Xem tất cả") { model.go(Screen.Notices) }
                }
                items(recent, key = { "notice-" + noticeKey(it) }) { n ->
                    Column(
                        Modifier.fillMaxWidth().clickable { model.readNotice(n) }.heightIn(min = 56.dp)
                            .padding(horizontal = Edge, vertical = 8.dp),
                    ) {
                        Text(noticeHeading(n.kind, n.body).second, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Muted(n.kind, small = true)
                    }
                }
            }
        }
    }
}

private fun entryKeys(entries: List<DayEntry>): List<String> {
    val seen = mutableMapOf<String, Int>()
    return entries.map { e ->
        val key = when (e) {
            is DayEntry.Lesson -> e.lesson.completionKey()
            is DayEntry.Due -> "d-${e.deadline.site}-${e.deadline.id}"
            is DayEntry.Exam -> "e-${e.exam.key}"
            is DayEntry.Event -> "g-${e.event.key}"
        }
        val n = seen.getOrDefault(key, 0)
        seen[key] = n + 1
        "$n-$key"
    }
}

private class DayNote(val text: String, val exam: Boolean)

/** Seven days; the underline marks the one on screen. */
@Composable
private fun WeekStrip(today: LocalDate, selected: LocalDate, note: (LocalDate) -> DayNote, choose: (LocalDate) -> Unit) {
    val colors = MaterialTheme.colorScheme
    val line = lumus.divider
    CappedFontScale(1.3f) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp).selectableGroup()) {
            for (d in stripDays(today)) {
                val on = d == selected
                val current = d == today
                val dayNote = note(d)
                val label = if (d.dayOfWeek.value == 7) "CN" else "T${d.dayOfWeek.value + 1}"
                val accent = if (on || current) colors.primary else colors.onSurfaceVariant
                Column(
                    Modifier.weight(1f)
                        .selectable(on, role = Role.Tab) { choose(d) }
                        .semantics(mergeDescendants = true) {
                            contentDescription = listOfNotNull(day(d), "hôm nay".takeIf { current }, dayNote.text.takeIf { it.isNotEmpty() })
                                .joinToString(", ")
                        }
                        .drawBehind {
                            val stroke = 2.dp.toPx()
                            val y = size.height - stroke / 2
                            drawLine(if (on) colors.primary else line, Offset(0f, y), Offset(size.width, y), stroke)
                        }
                        .padding(top = 6.dp, bottom = 8.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(label, style = MaterialTheme.typography.bodySmall, color = accent, fontWeight = if (current) FontWeight.SemiBold else FontWeight.Normal)
                    Text(
                        d.dayOfMonth.toString(),
                        style = MaterialTheme.typography.titleLarge,
                        color = if (on) colors.primary else colors.onSurface,
                        maxLines = 1,
                        softWrap = false,
                    )
                    Text(
                        dayNote.text.ifEmpty { " " },
                        fontSize = 12.sp,
                        lineHeight = 16.sp,
                        color = if (dayNote.exam) colors.error else colors.onSurfaceVariant,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
        }
    }
}

@Composable
private fun NowLine(now: Long) {
    val blue = MaterialTheme.colorScheme.primary
    Row(
        Modifier.fillMaxWidth().padding(horizontal = Edge, vertical = 8.dp)
            .semantics(mergeDescendants = true) { contentDescription = "Bây giờ ${clockText(now)}" },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        val scale = LocalDensity.current.fontScale.coerceAtLeast(1f)
        Text(
            clockText(now), Modifier.widthIn(min = 46.dp * scale),
            style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold, color = blue, maxLines = 1,
        )
        Box(Modifier.weight(1f).height(2.dp).background(blue))
    }
}

/** An hour or more with nothing on the clock. */
@Composable
private fun GapRow(gap: Gap) {
    val rule = lumus.rule
    GutterRow(
        Modifier.padding(vertical = 4.dp),
        gutter = { if (!gap.running) GutterTime(clockText(gap.from), MaterialTheme.colorScheme.onSurfaceVariant) },
    ) {
        Box(
            Modifier.fillMaxWidth().heightIn(min = 56.dp).drawBehind {
                val dash = 4.dp.toPx()
                drawLine(rule, Offset(0f, 0f), Offset(0f, size.height), 1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(dash, dash)))
            }.padding(start = 16.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(freeText(gap.until - gap.from), style = MaterialTheme.typography.bodyMedium)
        }
    }
}

/** One line that opens tomorrow; with no class left today, it names tomorrow's classes first. */
@Composable
private fun Tomorrow(lessons: List<LessonInfo>, summary: String, open: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Column(
        Modifier.fillMaxWidth().clickable(onClickLabel = "Xem ngày mai", onClick = open).heightIn(min = 56.dp).padding(vertical = 8.dp),
        verticalArrangement = Arrangement.Center,
    ) {
        Text("Ngày mai", Modifier.padding(horizontal = Edge), style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
        for (l in lessons) {
            GutterRow(Modifier.padding(top = 8.dp), gutter = { GutterTime(clockText(l.start), colors.onSurfaceVariant) }) {
                Text(l.name, style = MaterialTheme.typography.bodyLarge, textDecoration = if (l.off) TextDecoration.LineThrough else null)
                val room = joinDetails(if (l.off) "Nghỉ" else "", roomText(l.room).ifEmpty { null })
                if (room.isNotEmpty()) Muted(room.replaceFirstChar(Char::uppercaseChar))
            }
        }
        if (summary.isNotEmpty()) {
            Text(
                summary, Modifier.padding(horizontal = Edge).padding(top = if (lessons.isEmpty()) 2.dp else 8.dp),
                style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun Divider() = Hairline(Modifier.padding(horizontal = Edge).padding(top = 4.dp))

@Composable
private fun SectionTitle(text: String, action: String, onAction: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(start = Edge, end = 8.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
        TextButton(onAction) { Text(action) }
    }
}

internal fun roomText(room: String): String = when {
    room.isEmpty() -> ""
    room.startsWith("phòng", ignoreCase = true) || room.equals("Trực tuyến", ignoreCase = true) -> room
    else -> "phòng $room"
}

/** A class as a shaded block in its subject's colour; a cancelled one is struck through on the page. */
@Composable
internal fun LessonEntry(l: LessonInfo, now: Long, lessons: List<LessonInfo>, palette: Map<String, Int>, open: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val change = when {
        l.note == "Đổi phòng" -> "Đã đổi phòng"
        l.note == "Học bù" -> "Học bù"
        else -> ""
    }
    val extra = listOf(l.kind, l.group).filter { it.isNotBlank() }.joinToString(", ")
        .ifEmpty { if (l.room.isEmpty()) l.details else "" }
    val ended = lessonEnded(l, now)
    GutterRow(
        Modifier.padding(vertical = if (ended) 0.dp else 4.dp),
        gutter = { GutterTime(clockText(l.start), if (l.off || ended) colors.onSurfaceVariant else colors.onSurface) },
    ) {
        if (ended) {
            Box(Modifier.fillMaxWidth().clickable(onClick = open).heightIn(min = 48.dp), contentAlignment = Alignment.CenterStart) {
                Text(l.name, style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        } else
        if (l.off) {
            Column(Modifier.fillMaxWidth().clickable(onClick = open).heightIn(min = 56.dp).padding(vertical = 8.dp)) {
                Text(l.name, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold, color = colors.onSurfaceVariant, textDecoration = TextDecoration.LineThrough)
                Muted(joinDetails("Nghỉ", roomText(l.room).ifEmpty { null }))
            }
        } else {
            val shade = lessonColors(subjectAccent(palette, l.name, false), lumus.dark)
            val soft = colors.onSurfaceVariant
            Column(
                Modifier.fillMaxWidth().lessonHatch(shade).clickable(onClick = open)
                    .padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(l.name, style = MaterialTheme.typography.titleMedium.copy(fontSize = 18.sp, lineHeight = 24.sp), color = shade.name, maxLines = 3, overflow = TextOverflow.Ellipsis)
                Text(joinDetails("Đến ${clockText(l.end)}", roomText(l.room).ifEmpty { null }), color = soft, style = MaterialTheme.typography.bodyMedium)
                for (line in listOf(
                    change,
                    if (now >= l.start && now < l.end) "Đang học" else "",
                    extra,
                    clashWith(l, lessons)?.let { "Trùng giờ với $it" }.orEmpty(),
                )) if (line.isNotEmpty()) Text(line, color = soft, style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
}

@Composable
internal fun DueEntry(
    d: Deadline,
    ui: UiState,
    model: LumusModel,
    now: Long,
    isToday: Boolean,
    nearest: Boolean,
    gutter: String = clockText(d.due),
) {
    val colors = MaterialTheme.colorScheme
    val overdue = d.due <= now
    val color = when {
        overdue -> colors.error
        isToday -> lumus.deadline
        else -> colors.onSurface
    }
    val classroom = LocalClassroom.current
    val details = joinDetails(
        d.course,
        if (d.site == PERSONAL) "Việc riêng" else statusNote(d, classroom),
        if (overdue) "Đã quá hạn" else null,
        nightNote(d.due),
    )
    GutterRow(gutter = { GutterTime(gutter, color) }) {
        // Outside today the gutter holds the date, so the time joins the line.
        val timed = gutter == clockText(d.due)
        val left = todayRemaining(d, now)
        val line = when {
            // The nearest one says how long is left right under its name.
            nearest -> buildAnnotatedString {
                withStyle(SpanStyle(color = lumus.deadline, fontWeight = FontWeight.SemiBold)) {
                    append(if (timed) left else "${clockText(d.due)}, ${left.replaceFirstChar(Char::lowercaseChar)}")
                }
                if (details.isNotEmpty()) append("\n$details")
            }
            timed -> AnnotatedString(details)
            else -> leadText(clockText(d.due), color, details)
        }
        WorkRow(d.title, line, { openDeadline(model, d) }, big = nearest, tick = { TaskTick(d, model) })
        if (nearest) DeadlineActions(d, model)
    }
}

@Composable
internal fun ExamEntry(e: ExamRow, gutter: String, model: LumusModel, time: String = "", open: () -> Unit = { model.openExams() }) {
    GutterRow(gutter = { GutterTime(gutter, MaterialTheme.colorScheme.error) }) {
        WorkRow(
            e.name,
            leadText(if (time.isEmpty()) "Ca thi" else "Ca thi $time", MaterialTheme.colorScheme.error, examDetails(e)),
            open,
        )
    }
}

@Composable
internal fun EventRow(event: GoogleEvent, gutter: String, model: LumusModel) {
    val context = LocalContext.current
    var edit by remember(event.raw) { mutableStateOf(false) }
    GutterRow(gutter = { GutterTime(gutter, MaterialTheme.colorScheme.onSurface) }) {
        WorkRow(
            event.title,
            AnnotatedString(listOf(if (event.start.length > 10) "Đến ${event.end.substring(11, 16)}" else "", event.source, event.location).filter(String::isNotBlank).joinToString(", ")),
            if (event.editable) ({ edit = true }) else if (event.link.isNotEmpty()) ({ openLink(context, event.link) }) else null,
        )
    }
    if (edit) GoogleEditor(model, LocalDate.parse(event.start.take(10)), event) { edit = false }
}

/** A schedule change that still needs a decision, or that no lesson on screen shows. */
@Composable
private fun ChangeRow(change: ChangeInfo, applying: Boolean, model: LumusModel, modifier: Modifier) {
    Column(modifier.padding(horizontal = Edge).padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(change.summary, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
        if (change.quote.isNotBlank()) Muted(change.quote, maxLines = 4)
        ChangeButtons(change, applying, model)
        Hairline(Modifier.padding(top = 4.dp))
    }
}

@Composable
private fun ChangeButtons(change: ChangeInfo, applying: Boolean, model: LumusModel) {
    val context = LocalContext.current
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (change.applied) {
            LButton("Đã hiểu", { model.syncChanges(change, ChangeAction.ACKNOWLEDGE) }, kind = Kind.Tint, enabled = !applying)
            LButton("Hoàn tác", { model.syncChanges(change, ChangeAction.UNDO) }, kind = Kind.Quiet, enabled = !applying)
        } else {
            if (change.missingTime) Muted("Thiếu giờ cụ thể, xem bài gốc", Modifier.padding(vertical = 14.dp), small = true)
            else LButton("Áp dụng", { model.syncChanges(change, ChangeAction.ACCEPT) }, kind = Kind.Tint, enabled = !applying)
            LButton("Bỏ qua", { model.syncChanges(change, ChangeAction.DISMISS) }, kind = Kind.Quiet, enabled = !applying)
        }
        if (change.link.startsWith("https://")) LButton("Xem nguồn", { openLink(context, change.link) }, kind = Kind.Quiet)
    }
}

/** Everything about one class: the original sentence of a change, Hoàn tác, and ticking it off. */
@Composable
private fun LessonSheet(
    l: LessonInfo,
    date: LocalDate,
    now: Long,
    change: ChangeInfo?,
    applying: Boolean,
    model: LumusModel,
    dismiss: () -> Unit,
) {
    ChoiceSheet(l.name, dismiss) {
        item("details") {
            Column(Modifier.padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("${day(date)}, ${clockText(l.start)} đến ${clockText(l.end)}")
                Muted(
                    joinDetails(
                        roomText(l.room).replaceFirstChar(Char::uppercaseChar),
                        l.kind.ifEmpty { null }, l.group.ifEmpty { null }, l.note.ifEmpty { null },
                    ).ifEmpty { l.details },
                )
                if (change != null) {
                    Hairline()
                    Text(change.summary.substringAfter('\n'), fontWeight = FontWeight.SemiBold)
                    if (change.quote.isNotBlank()) Muted(change.quote)
                    ChangeButtons(change, applying, model)
                }
                if (!l.off) {
                    LButton(
                        if (now >= l.end) "Đánh dấu đã kết thúc" else "Đánh dấu đã kết thúc sớm",
                        { dismiss(); model.markComplete(l.completionKey(), true) },
                        Modifier.fillMaxWidth(), kind = Kind.Tint,
                    )
                }
                LButton("Xem trong Lịch", { dismiss(); model.openWeek(date) }, Modifier.fillMaxWidth(), kind = Kind.Quiet)
            }
        }
    }
}

/**
 * At most one suggestion at a time, in this order: sign in again, allow reminders, get the
 * timetable, then what Lumus read in the notices.
 */
@Composable
private fun Suggestion(ui: UiState, model: LumusModel, signInShownBelow: Boolean) {
    val blocked = rememberNotificationBlock(ui)
    val pad = Modifier.padding(horizontal = Edge).padding(top = 14.dp)
    when {
        pendingSignInSites(ui.sites).isNotEmpty() -> if (!signInShownBelow) Column(pad) { SignInLines(ui, model) }
        // A missing permission is the reminder offer's business, and a "Không" there stays a no.
        blocked != null && !missingPermission(LocalContext.current) -> NotificationBlockWarning(blocked, pad)
        ui.portal?.fetched == 0L -> Column(pad) {
            if (ui.portalPhase == PortalPhase.Idle) {
                Text("Chưa có thời khoá biểu cho học kỳ này.", style = MaterialTheme.typography.bodyMedium)
                TextButton(model::startPortal, contentPadding = PaddingValues(vertical = 8.dp)) { Text("Lấy từ Portal") }
            } else {
                Muted("Đang cập nhật thời khoá biểu…")
            }
        }
        else -> IntelligenceToday(ui, model)
    }
}

/** One quiet line; open it to see finished work by day and undo a mistake. */
private fun LazyListScope.completed(
    finished: List<Deadline>,
    ended: List<LessonInfo>,
    open: Boolean,
    ui: UiState,
    model: LumusModel,
    toggle: () -> Unit,
) {
    item(key = "done") {
        Divider()
        Row(
            Modifier.fillMaxWidth().clickable(onClickLabel = if (open) "Thu gọn" else "Mở", onClick = toggle)
                .heightIn(min = 48.dp).padding(horizontal = Edge),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Muted("Đã xong ${finished.size + ended.size}", Modifier.weight(1f))
            androidx.compose.material3.Icon(
                icon("down"), null,
                Modifier.size(18.dp).rotate(if (open) 180f else 0f),
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    if (!open) return
    val tasks = finished.groupBy { dayOf(it.due) }
    val classes = ended.groupBy { dayOf(it.start) }
    for (day in (tasks.keys + classes.keys).sorted()) {
        item(key = "done-$day") {
            Column(Modifier.padding(horizontal = 8.dp)) {
                Muted(longDay(day), Modifier.padding(start = 12.dp, top = 8.dp), small = true)
                for (l in classes[day].orEmpty()) {
                    CompletedRow(l.name, "Buổi học, ${clockText(l.start)} đến ${clockText(l.end)}") {
                        model.markComplete(l.completionKey(), false)
                    }
                }
                for (d in tasks[day].orEmpty()) CompletedTask(d, ui.canUndoMark(d), model)
            }
        }
    }
}
