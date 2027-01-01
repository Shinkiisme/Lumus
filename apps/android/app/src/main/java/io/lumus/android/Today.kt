package io.lumus.android

import androidx.compose.ui.draw.alpha
import androidx.compose.material3.LocalContentColor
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

@OptIn(ExperimentalMaterial3Api::class, androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
fun TodayTab(
    ui: UiState,
    modifier: Modifier,
    model: LumusModel,
    list: LazyListState,
    header: @Composable (String, String) -> Unit,
) {
    val now = now()
    val today = dayOf(now)
    val tomorrow = today.plusDays(1)
    var showDone by rememberSaveable { mutableStateOf(false) }
    var showChanges by rememberSaveable { mutableStateOf(false) }
    var openLesson by remember { mutableStateOf<String?>(null) }
    var openChange by remember { mutableStateOf<String?>(null) }

    val all = remember(ui.agenda, ui.personal, ui.completed, now) { allDeadlines(ui, now) }
    val exams = remember(ui.exams) { ui.exams?.rows.orEmpty().filter { it.at != null } }
    fun examsOn(d: LocalDate) = exams.filter { dayOf(it.at!!) == d }
    // Cancelled classes are not shown; what cancelled them can still be undone below.
    fun allLessons(d: LocalDate) = ui.lessonsAhead.firstOrNull { it.date == d.toString() }?.lessons.orEmpty().filter { !it.off }
    // A lesson the student ticked off moves to Đã xong.
    fun lessonsOn(d: LocalDate) = allLessons(d).filter { it.completionKey() !in ui.completed }
    val week = remember(ui.lessonsAhead) { ui.lessonsAhead.flatMap { it.lessons } }

    val palette = rememberPalette(ui)
    val blocks = blocksToCome(lessonsOn(today), examsOn(today), now)
    val lead = blocks.firstOrNull()
    // With nothing left today, the first class of the next day that has one takes its place.
    val next = if (lead != null) null else {
        val days = (ui.lessonsAhead.map { LocalDate.parse(it.date) } + exams.map { dayOf(it.at!!) }).filter { it > today }.sorted().distinct()
        days.firstNotNullOfOrNull { d -> blocksToCome(lessonsOn(d), examsOn(d), now).firstOrNull() }
    }
    val timetable = (ui.portal?.fetched ?: 0L) > 0L
    val campusShown = ui.twoCampuses

    val open = all.filter { it.status != DeadlineStatus.SUBMITTED }
    val late = open.filter { it.due <= now }.sortedBy { it.due }
    val dueToday = dueOn(all, today, now).filter { it.due > now }
    val (ownToday, workToday) = dueToday.partition { it.site == PERSONAL }
    val timedEvents = ui.google.events.filter { it.start.length > 10 && it.start.take(10) == today.toString() }
    val allDay = ui.google.events.filter { googleOn(it.start, it.end, today) } - timedEvents.toSet()
    val tomorrowWork = dueOn(all, tomorrow, now)
    val tomorrowBlocks = blocksToCome(lessonsOn(tomorrow), examsOn(tomorrow), now)
        .filter { next == null || it != next }

    val attached = remember(ui.lessonsAhead, ui.changes) {
        ui.lessonsAhead.flatMap { day ->
            day.lessons.mapNotNull { l -> changeFor(l, LocalDate.parse(day.date), ui.changes)?.let { l.completionKey() to it } }
        }.toMap()
    }
    val onScreen = (blocks + tomorrowBlocks + listOfNotNull(next)).mapNotNull { it.lesson?.completionKey()?.let(attached::get) }
    val waiting = changeCards(ui.changes - onScreen.toSet())

    val finished = all.filter { it.status == DeadlineStatus.SUBMITTED }
    val ended = week.filter { it.completionKey() in ui.completed }

    val noSource = !ui.hasDeadlineSource && !ui.hasTimetable
    val loading = ui.connectingSites.isNotEmpty() || ui.agenda == null && ui.loading
    val off = ui.sites.isNotEmpty() && ui.sites.none { it.enabled } && !ui.hasTimetable

    openLesson?.let { key ->
        week.firstOrNull { it.completionKey() == key }?.let { l ->
            LessonSheet(l, dayOf(l.start), now, attached[key], ui.applying, model) { openLesson = null }
        }
    }
    openChange?.let { id ->
        ui.changes.firstOrNull { it.id == id }?.let { ChangeSheet(it, ui.applying, model) { openChange = null } }
    }

    @Composable
    fun Big(block: DayBlock, running: Boolean) {
        val lesson = block.lesson
        if (lesson == null) {
            val exam = block.exam!!
            val (room, campus) = splitRoom(exam.place)
            val time = "Thi lúc ${clockText(block.start)}" + if (campusShown && campus != null) ", cơ sở $campus" else ""
            BigBlock(subjectIndex(palette, exam.name), BlockKind.Exam, "Thi ${exam.name}", time, room, null) {
                model.openWeek(dayOf(block.start))
            }
            return
        }
        val (room, campus) = splitRoom(lesson.room)
        val span = if (running) "Đang học, đến ${clockText(lesson.end)}" else "${clockText(lesson.start)} đến ${clockText(lesson.end)}"
        val time = listOfNotNull(span, campus?.takeIf { campusShown }?.let { "cơ sở $it" }).joinToString(", ")
        val former = formerRoom(lesson, week)
        val note = when {
            former != null -> "đổi từ $former"
            lesson.note == "Đổi phòng" -> "đã đổi phòng"
            else -> lesson.note.replaceFirstChar(Char::lowercaseChar)
        }
        val clash = clashWith(lesson, allLessons(dayOf(lesson.start)))?.let { "Trùng giờ với $it" }
        BigBlock(subjectIndex(palette, lesson.name), BlockKind.Next, lesson.name, listOfNotNull(time, clash).joinToString("\n"), room, note) {
            openLesson = lesson.completionKey()
        }
    }

    @Composable
    fun Small(block: DayBlock) {
        val lesson = block.lesson
        if (lesson == null) {
            val exam = block.exam!!
            BlockRow(
                subjectIndex(palette, exam.name), BlockKind.Exam, "Thi ${exam.name}",
                joinDetails(clockText(block.start), roomLine(exam.place, campusShown)),
            ) { model.openWeek(dayOf(block.start)) }
            return
        }
        val time = "${clockText(lesson.start)} đến ${clockText(lesson.end)}"
        val note = when {
            lesson.note == "Đổi phòng" -> "đã đổi phòng"
            else -> lesson.note.ifEmpty { null }
        }
        BlockRow(
            subjectIndex(palette, lesson.name), BlockKind.Normal, lesson.name,
            joinDetails(time, roomLine(lesson.room, campusShown), note),
        ) { openLesson = lesson.completionKey() }
    }

    PullToRefreshBox(
        isRefreshing = ui.loading || ui.classroomBusy,
        onRefresh = { model.refresh(); model.loadExams(false) },
        modifier = modifier,
    ) {
        LazyColumn(Modifier.fillMaxSize().page(), list, PaddingValues(bottom = AskRoom)) {
            item(key = "header") { header(weekday(today), "${today.dayOfMonth} tháng ${today.monthValue}") }
            ui.correction?.let { item("correction") { AfterCorrection(it, model) } }
            item(key = "suggestion") { Suggestion(ui, model, signInShownBelow = noSource) }
            item(key = "head-space") { Spacer(Modifier.height(15.dp)) }

            if (noSource || off || loading && blocks.isEmpty()) item(key = "no-data") {
                Column(Modifier.padding(horizontal = Edge).padding(bottom = 18.dp)) {
                    Text(
                        when {
                            loading -> "Đang tải deadline…"
                            off -> deadlinesEmptyText(ui.sites, false)
                            else -> NO_DATA
                        },
                        style = MaterialTheme.typography.bodyLarge,
                    )
                    if (loading) LinearProgressIndicator(Modifier.fillMaxWidth().padding(top = 12.dp))
                    else if (!off) Column(Modifier.padding(top = 4.dp)) { SignInLines(ui, model) { null } }
                }
            }

            if (lead == null && timetable && !loading) item(key = "no-class") {
                Column(Modifier.padding(horizontal = Edge)) {
                    Text(
                        wide(dayOver(allLessons(today).isNotEmpty(), examsOn(today).isNotEmpty()), -0.028f, 0.09f),
                        Modifier.semantics { heading() }, style = lumusStyle(22f, 1.45f, -0.028f, FontWeight.SemiBold),
                    )
                    next?.let {
                        Text(
                            comingUp(it.exam != null, clockText(it.start), dayWords(dayOf(it.start), today)),
                            style = MaterialTheme.typography.bodyMedium, color = lumus.ink2,
                        )
                    }
                    Spacer(Modifier.height(if (next != null && LocalDom.current != null) 40.dp else 18.dp))
                }
            }
            lead?.let { block ->
                item(key = "lead") {
                    val marker = classMarker(block.start, block.end, now)
                    Column(Modifier.padding(horizontal = Edge)) {
                        TimeMarker(marker.text, marker.progress)
                        Spacer(Modifier.height(10.dp))
                        Big(block, running = now >= block.start)
                    }
                }
            }
            next?.let { block ->
                item(key = "next") {
                    val date = dayOf(block.start)
                    Column(Modifier.padding(horizontal = Edge)) {
                        TimeMarker(
                            when {
                                date == tomorrow -> "Ngày mai"
                                date < today.plusDays(7) -> weekday(date)
                                else -> "${date.dayOfMonth} tháng ${date.monthValue}"
                            },
                            0f,
                        )
                        Spacer(Modifier.height(10.dp))
                        Big(block, running = false)
                    }
                }
            }
            items(blocks.filter { it != lead }, key = { "block-" + (it.lesson?.completionKey() ?: it.exam!!.key) }) { block ->
                Box(Modifier.padding(start = Edge, end = Edge, top = 10.dp)) { Small(block) }
            }

            items(allDay, key = { "all-" + it.key }) { event -> PlainRow("Cả ngày", event.title, event.source, onClick = eventAction(event, model)) }
            items(timedEvents, key = { "event-" + it.key }) { event ->
                PlainRow(
                    event.start.substring(11, 16), event.title,
                    listOf("Đến ${event.end.substring(11, 16)}", event.source, event.location).filter(String::isNotBlank).joinToString(", "),
                    onClick = eventAction(event, model),
                )
            }
            items(ownToday, key = { "own-" + it.id }) { d ->
                PlainRow(clockText(d.due), d.title, "Việc cá nhân", onClick = { openDeadline(model, d) }) { TaskTick(d, palette, model) }
            }

            if (waiting.isNotEmpty()) item(key = "waiting") {
                Column(Modifier.padding(top = 18.dp)) {
                    SectionLine("Cần bạn xác nhận")
                    Spacer(Modifier.height(6.dp))
                    for (change in if (showChanges) waiting else waiting.take(1)) {
                        val names = ui.changes.filter { it.notice == change.notice }.map { it.summary.substringBefore('\n') }.distinct()
                        // A notice about several courses has no colour of its own.
                        val several = change.onlyRead || change.notice.isNotEmpty() && names.size > 1
                        val course = if (several) null else subjectIndex(palette, change.summary.substringBefore('\n'))
                        ChangeBlock(change, today, course, campusShown, ui.applying, model) { openChange = change.id }
                        Spacer(Modifier.height(6.dp))
                    }
                    if (waiting.size > 1) TextButton({ showChanges = !showChanges }, Modifier.padding(start = 10.dp)) {
                        Text(if (showChanges) "Thu gọn" else "Xem cả ${waiting.size} thay đổi")
                    }
                }
            }

            // Only the nearest exam of the coming week, on one line.
            exams.filter { dayOf(it.at!!) in tomorrow..today.plusDays(7) }.minByOrNull { it.at!! }?.let { exam ->
                item(key = "exam-line") {
                    val days = java.time.temporal.ChronoUnit.DAYS.between(today, dayOf(exam.at!!))
                    Row(
                        Modifier.fillMaxWidth().rowGround().clickable(onClickLabel = "Xem trong Lịch") { model.openWeek(dayOf(exam.at!!)) }
                            .padding(horizontal = RowPad).padding(top = 6.dp).heightIn(min = 48.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Text("Thi ${exam.name}", Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge, color = lumus.ink2, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Text("còn $days ngày", style = lumusStyle(16f, 1.45f, -0.014f, FontWeight.SemiBold))
                    }
                }
            }

            if (ui.hasDeadlineSource || all.isNotEmpty()) {
                item(key = "due") {
                    Column(Modifier.padding(top = 6.dp)) {
                        SectionLine("Cần nộp hôm nay") { RoundPlus { model.newTask(today = true) } }
                        Spacer(Modifier.height(2.dp))
                    }
                }
                items(late + workToday, key = { "due-${it.site}-${it.id}" }) { d ->
                    DueLine(d, ui, model, palette, now, Modifier.animateItem(), if (d.due <= now) lateText(d.due, now) else clockText(d.due))
                }
                if (late.isEmpty() && dueToday.isEmpty() && ui.hasDeadlineSource && !loading) item(key = "all-in") {
                    val nearest = open.filter { it.due > now }.minByOrNull { it.due }
                    WorkLine(
                        "Bạn đã nộp hết",
                        nearest?.let { "Bài gần nhất là ${clockText(it.due)} ${dayWords(dayOf(it.due), today)}" }.orEmpty(),
                        "",
                    ) { TickCircle("Đã nộp hết", null, done = true, onToggle = null) }
                }
            } else if (!noSource) item(key = "no-courses") {
                Column(Modifier.padding(horizontal = Edge).padding(top = 18.dp)) {
                    Text("Chưa có deadline từ Courses.", style = MaterialTheme.typography.bodyLarge)
                    SignInLines(ui, model) { null }
                    TextButton({ model.newTask() }, contentPadding = PaddingValues(0.dp)) { Text("Thêm việc") }
                }
            }

            if (tomorrowBlocks.isNotEmpty() || tomorrowWork.isNotEmpty()) {
                item(key = "tomorrow") {
                    Column(Modifier.padding(top = 10.dp)) {
                        SectionLine(if (tomorrowBlocks.isEmpty()) "Cần nộp ngày mai" else "Ngày mai")
                        Spacer(Modifier.height(if (tomorrowBlocks.isEmpty()) 2.dp else 6.dp))
                    }
                }
                items(tomorrowBlocks, key = { "tomorrow-" + (it.lesson?.completionKey() ?: it.exam!!.key) }) { block ->
                    Box(Modifier.padding(start = Edge, end = Edge, bottom = 4.dp)) { Small(block) }
                }
                items(tomorrowWork, key = { "tomorrow-${it.site}-${it.id}" }) { d ->
                    DueLine(d, ui, model, palette, now, Modifier.animateItem(), clockText(d.due))
                }
            }

            item(key = "hint") { if (!hasProblem(ui)) IntelligenceToday(ui, model) }

            if (finished.isNotEmpty() || ended.isNotEmpty()) completed(finished, ended, showDone, ui, model) { showDone = !showDone }
        }
    }
}

/** A problem that takes the page's one suggestion. */
@Composable
private fun hasProblem(ui: UiState): Boolean =
    pendingSignInSites(ui.sites).isNotEmpty() || ui.portal?.fetched == 0L ||
        rememberNotificationBlock(ui) != null ||
        offerReminder(ui.sample, ui.agenda?.items?.size ?: 0, !missingPermission(LocalContext.current), (LocalContext.current.applicationContext as LumusApp).reminderAnswered)

/**
 * At most one suggestion at a time, in this order: sign in again, allow reminders, get the
 * timetable. What Lumus read in the notices comes last, at the end of the day.
 */
@Composable
private fun Suggestion(ui: UiState, model: LumusModel, signInShownBelow: Boolean) {
    val context = LocalContext.current
    val blocked = rememberNotificationBlock(ui)
    val app = context.applicationContext as LumusApp
    val site = pendingSignInSites(ui.sites).firstOrNull()
    val pad = Modifier.padding(horizontal = Edge).padding(top = 12.dp)
    when {
        site != null -> if (!signInShownBelow) {
            val connecting = site.key in ui.connectingSites
            SuggestionRow(
                if (connecting) "Courses ${site.name} đang hoàn tất ở nền…" else "Đăng nhập Courses ${site.name} để cập nhật deadline.",
                "Đăng nhập".takeIf { !connecting }, pad,
            ) { model.startLogin(site) }
        }
        offerReminder(ui.sample, ui.agenda?.items?.size ?: 0, !missingPermission(context), app.reminderAnswered) -> ReminderOffer(ui, model, pad)
        // A missing permission is the reminder offer's business, and a "Không" there stays a no.
        blocked != null && !missingPermission(context) -> NotificationBlockWarning(blocked, pad)
        ui.portal?.fetched == 0L -> if (ui.portalPhase == PortalPhase.Idle) {
            SuggestionRow("Chưa có thời khoá biểu cho học kỳ này.", "Lấy từ Portal", pad, model::startPortal)
        } else SuggestionRow("Đang cập nhật thời khoá biểu…", null, pad) {}
    }
}

@Composable
private fun SuggestionRow(text: String, action: String?, modifier: Modifier, onAction: () -> Unit) {
    Row(modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = lumus.ink2)
        if (action != null) TextButton(onAction) { Text(action) }
    }
}

/** The next class or exam: name and time at the top, the room large at the bottom. */
@Composable
private fun BigBlock(course: Int, kind: BlockKind, name: String, time: String, room: String, note: String?, open: () -> Unit) {
    CourseBlock(course, kind, 16.dp, Hatch(0.47f, 0.74f), Modifier.fillMaxWidth(), open) {
        Column(Modifier.heightIn(min = 156.dp).padding(start = 20.dp, end = 15.dp, top = 15.dp, bottom = 12.dp), verticalArrangement = Arrangement.SpaceBetween) {
            Column {
                Text(wide(name, -0.024f), style = lumusStyle(21f, 1.24f, -0.024f, FontWeight.SemiBold), maxLines = 3, overflow = TextOverflow.Ellipsis)
                Text(time, Modifier.padding(top = 2.dp).alpha(0.86f), style = lumusStyle(16f, 1.45f, -0.008f))
            }
            Column(Modifier.padding(top = 8.dp)) {
                if (!note.isNullOrEmpty()) Text(note, Modifier.alpha(0.86f), style = lumusStyle(14f, 1.45f, -0.006f))
                if (room.isNotEmpty()) Text(room, style = lumusStyle(30f, 1.2f, -0.035f, FontWeight.SemiBold), maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** A later class or an exam as one low block. */
@Composable
internal fun BlockRow(course: Int, kind: BlockKind, name: String, details: String, open: () -> Unit) {
    CourseBlock(course, kind, 15.dp, Hatch(0.52f, 0.95f), Modifier.fillMaxWidth(), open) {
        Column(Modifier.heightIn(min = 66.dp).padding(horizontal = 20.dp, vertical = 8.dp), verticalArrangement = Arrangement.Center) {
            Text(wide(name, -0.02f), style = lumusStyle(16.5f, 1.35f, -0.02f, FontWeight.SemiBold), maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(details, Modifier.alpha(0.86f), style = lumusStyle(14.5f, 1.45f, -0.006f), maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** A timed task or event: its time, its name and where it comes from, without block or colour. */
@Composable
private fun PlainRow(time: String, title: String, source: String, onClick: (() -> Unit)?, tick: (@Composable () -> Unit)? = null) {
    Row(
        Modifier.fillMaxWidth().rowGround().then(if (onClick == null) Modifier else Modifier.clickable(onClick = onClick))
            .padding(horizontal = RowPad).padding(top = 10.dp).heightIn(min = 56.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text(time, style = lumusStyle(15f, 1.45f, -0.012f, FontWeight.SemiBold))
        Column(Modifier.weight(1f)) {
            Text(title, style = lumusStyle(16.5f, 1.35f, -0.02f, FontWeight.SemiBold), maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (source.isNotEmpty()) Text(source, style = lumusStyle(14.5f, 1.45f, -0.006f), color = lumus.ink2, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        tick?.invoke()
    }
}

@Composable
private fun eventAction(event: GoogleEvent, model: LumusModel): (() -> Unit)? {
    val context = LocalContext.current
    var edit by remember(event.raw) { mutableStateOf(false) }
    if (edit) GoogleEditor(model, LocalDate.parse(event.start.take(10)), event) { edit = false }
    return if (event.editable) ({ edit = true }) else if (event.link.isNotEmpty()) ({ openLink(context, event.link) }) else null
}

/** A change waiting for the student, on a block of its course; pressing it shows the original words. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun ChangeBlock(change: ChangeInfo, today: LocalDate, course: Int?, twoCampuses: Boolean, applying: Boolean, model: LumusModel, open: () -> Unit) {
    val (title, line) = if (change.isNotice) change.title to cardLines(change.lines) else changeCard(change.summary, today, twoCampuses)
    CourseBlock(
        course, BlockKind.Normal, 16.dp, Hatch(0.62f, 0.9f),
        Modifier.padding(horizontal = Edge).fillMaxWidth(), open,
    ) {
        Column(Modifier.padding(start = 20.dp, end = 16.dp, top = 15.dp, bottom = 12.dp)) {
            Text(wide(title, -0.02f), style = lumusStyle(17f, 1.35f, -0.02f, FontWeight.SemiBold), maxLines = 3, overflow = TextOverflow.Ellipsis)
            Text(line, Modifier.alpha(0.86f).padding(bottom = 8.dp), style = lumusStyle(15f, 1.45f, -0.006f))
            val needsHour = change.missingTime && !change.applied && change.due.isNotEmpty()
            var hour by remember(change.id) { mutableStateOf("") }
            if (needsHour) HourField(change, hour) { hour = it }
            else if (change.missingTime && !change.applied) Text("Thiếu giờ cụ thể, xem bài gốc", style = MaterialTheme.typography.bodySmall)
            val ink = LocalContentColor.current
            val context = LocalContext.current
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                if (change.onlyRead) {
                    Pill("Mở thông báo", { openLink(context, change.link) }, primary = true, height = 40.dp)
                    Pill("Đã xem", { model.syncChanges(change, ChangeAction.DISMISS) }, height = 40.dp, bare = ink, enabled = !applying)
                } else if (change.applied) {
                    Pill("Đã hiểu", { model.syncChanges(change, ChangeAction.ACKNOWLEDGE) }, primary = true, height = 40.dp, enabled = !applying)
                    Pill("Hoàn tác", { model.syncChanges(change, ChangeAction.UNDO) }, height = 40.dp, bare = ink, enabled = !applying)
                } else {
                    if (!change.missingTime || needsHour) Pill("Thêm vào lịch", { model.syncChanges(change, ChangeAction.ACCEPT, typedDue(change, hour)) }, primary = true, height = 40.dp, enabled = !applying && (!needsHour || hour.digits().length == 4))
                    Pill("Bỏ qua", { model.syncChanges(change, ChangeAction.DISMISS) }, height = 40.dp, bare = ink, enabled = !applying)
                }
            }
        }
    }
}

/** The original sentence behind a change, its source and its choices. */
@Composable
private fun ChangeSheet(change: ChangeInfo, applying: Boolean, model: LumusModel, dismiss: () -> Unit) {
    ChoiceSheet(if (change.isNotice) change.title else change.summary.substringBefore('\n'), dismiss) {
        item("change") {
            Column(Modifier.padding(horizontal = 12.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (change.isNotice) for (line in change.lines) Text(line)
                else Text(scheduleText(change.summary.substringAfter('\n'), true), fontWeight = FontWeight.SemiBold)
                if (change.quote.isNotBlank()) Muted(change.quote)
                ChangeButtons(change, applying, model)
            }
        }
    }
}

internal fun roomText(room: String): String = when {
    room.isEmpty() -> ""
    room.startsWith("phòng", ignoreCase = true) || room.equals("Trực tuyến", ignoreCase = true) -> room
    else -> "phòng $room"
}

/** A class as a shaded block in its subject's colour; a cancelled one is struck through on the page. */
@Composable
internal fun LessonEntry(l: LessonInfo, now: Long, twoCampuses: Boolean, lessons: List<LessonInfo>, palette: Map<String, Int>, open: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val change = listOfNotNull(
        when (l.note) {
            "Đổi phòng" -> "Đã đổi phòng"
            "Học bù", "Đổi lịch" -> l.note
            else -> null
        },
        MINE.takeIf { l.mine },
    ).joinToString(", ")
    val extra = l.kind
    val ended = lessonEnded(l, now)
    GutterRow(
        Modifier.padding(vertical = if (ended) 0.dp else 4.dp),
        gutter = { GutterTime(clockText(l.start), if (l.off || ended) colors.onSurfaceVariant else colors.onSurface) },
    ) {
        if (ended) {
            Box(Modifier.fillMaxWidth().rowBleed().clickable(onClick = open).padding(horizontal = RowPad).heightIn(min = 48.dp), contentAlignment = Alignment.CenterStart) {
                Text(l.name, style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        } else
        if (l.off) {
            Column(Modifier.fillMaxWidth().rowBleed().clickable(onClick = open).heightIn(min = 56.dp).padding(horizontal = RowPad, vertical = 8.dp)) {
                Text(l.name, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold, color = colors.onSurfaceVariant, textDecoration = TextDecoration.LineThrough)
                Muted(joinDetails("Nghỉ", roomLine(l.room, twoCampuses)))
            }
        } else {
            CourseBlock(subjectIndex(palette, l.name), BlockKind.Normal, 15.dp, Hatch(0.52f, 0.95f), Modifier.fillMaxWidth(), open) {
            val soft = LocalContentColor.current.copy(alpha = 0.86f)
            Column(
                Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(l.name, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = TextOverflow.Ellipsis)
                Text(joinDetails("Đến ${clockText(l.end)}", roomLine(l.room, twoCampuses)), color = soft, style = MaterialTheme.typography.bodyMedium)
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
}

@Composable
internal fun DueEntry(d: Deadline, ui: UiState, model: LumusModel, now: Long, isToday: Boolean) {
    val colors = MaterialTheme.colorScheme
    val palette = rememberPalette(ui)
    val color = when {
        d.due <= now -> colors.error
        else -> colors.onSurface
    }
    val classroom = LocalClassroom.current
    val details = joinDetails(
        d.course,
        if (d.site == PERSONAL) "Việc riêng" else statusNote(d, classroom),
        if (d.due <= now) "Đã quá hạn" else null,
        nightNote(d.due),
    )
    GutterRow(gutter = { GutterTime(clockText(d.due), color) }) {
        val left = if (isToday) todayRemaining(d, now) else ""
        WorkRow(d.title, AnnotatedString(listOf(left, details).filter(String::isNotBlank).joinToString(", ")), { openDeadline(model, d) }, tick = { TaskTick(d, palette, model) })
    }
}

@Composable
internal fun ExamEntry(e: ExamRow, time: String, palette: Map<String, Int>, twoCampuses: Boolean, past: Boolean = false, open: () -> Unit) {
    Box(Modifier.padding(horizontal = Edge, vertical = 4.dp)) {
        BlockRow(subjectIndex(palette, e.name), if (past) BlockKind.Finished else BlockKind.Exam, "Thi ${e.name}",
            listOf(time, examDetails(e, twoCampuses), if (e.mine) MINE else "").filter(String::isNotBlank).joinToString(", "), open)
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

/** The hour and day of a move that named only a day, as the core reads it. */
private fun typedDue(change: ChangeInfo, hour: String) =
    if (hour.isEmpty()) "" else timeText(hour) + " " + change.due

/** The notice gave the new day only; the student adds the hour. */
@Composable
private fun HourField(change: ChangeInfo, hour: String, set: (String) -> Unit) {
    DigitField(
        hour, set, 4, ::timeText,
        Modifier.fillMaxWidth(),
        label = "Giờ nộp ngày ${change.due}",
        placeholder = "hh:mm",
    )
}

@Composable
private fun ChangeButtons(change: ChangeInfo, applying: Boolean, model: LumusModel) {
    val context = LocalContext.current
    InlineReport(change.correction())
    val needsHour = change.missingTime && !change.applied && change.due.isNotEmpty()
    var hour by remember(change.id) { mutableStateOf("") }
    if (needsHour) HourField(change, hour) { hour = it }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (change.onlyRead) {
            LButton("Đã xem", { model.syncChanges(change, ChangeAction.DISMISS) }, kind = Kind.Tint, enabled = !applying)
        } else if (change.applied) {
            LButton("Đã hiểu", { model.syncChanges(change, ChangeAction.ACKNOWLEDGE) }, kind = Kind.Tint, enabled = !applying)
            LButton("Hoàn tác", { model.syncChanges(change, ChangeAction.UNDO) }, kind = Kind.Quiet, enabled = !applying)
        } else {
            if (change.missingTime && !needsHour) Muted("Thiếu giờ cụ thể, xem bài gốc", Modifier.padding(vertical = 14.dp), small = true)
            else LButton("Áp dụng", { model.syncChanges(change, ChangeAction.ACCEPT, typedDue(change, hour)) }, kind = Kind.Tint, enabled = !applying && (!needsHour || hour.digits().length == 4))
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
                        lessonRoom(l.room),
                        l.kind.ifEmpty { null }, l.group.ifEmpty { null }, l.note.ifEmpty { null },
                    ).ifEmpty { l.details },
                )
                if (change != null) {
                    Hairline()
                    Text(scheduleText(change.summary.substringAfter('\n'), true), fontWeight = FontWeight.SemiBold)
                    if (change.quote.isNotBlank()) Muted(change.quote)
                    ChangeButtons(change, applying, model)
                }
                LButton("Sửa", { dismiss(); model.openEdit(l.id) }, Modifier.fillMaxWidth(), kind = Kind.Tint)
                if (!l.off) {
                    LButton(
                        if (now >= l.end) "Đánh dấu đã kết thúc" else "Đánh dấu đã kết thúc sớm",
                        { dismiss(); model.markComplete(l.completionKey(), true) },
                        Modifier.fillMaxWidth(), kind = Kind.Tint,
                    )
                }
                LButton("Nhắn Lumus về buổi này", { dismiss(); model.go(Screen.Assistant(ask = true, about = aboutOf(l))) }, Modifier.fillMaxWidth(), kind = Kind.Quiet)
                LButton("Xem trong Lịch", { dismiss(); model.openWeek(date) }, Modifier.fillMaxWidth(), kind = Kind.Quiet)
            }
        }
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
        Spacer(Modifier.height(10.dp))
        Row(
            Modifier.fillMaxWidth().rowGround().clickable(onClickLabel = if (open) "Thu gọn" else "Mở", onClick = toggle)
                .heightIn(min = 48.dp).padding(horizontal = RowPad),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Đã xong ${finished.size + ended.size}", Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = lumus.ink2)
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
            Column {
                Muted(longDay(day), Modifier.padding(start = Edge, top = 8.dp), small = true)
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

internal fun dayOver(lessons: Boolean, exams: Boolean) = when {
    lessons -> "Hôm nay hết tiết rồi"
    exams -> "Hôm nay thi xong rồi"
    else -> "Hôm nay không có tiết"
}

internal fun comingUp(exam: Boolean, time: String, day: String) =
    if (exam) "Kế tiếp là ca thi lúc $time $day" else "Tiết kế tiếp là $time $day"
