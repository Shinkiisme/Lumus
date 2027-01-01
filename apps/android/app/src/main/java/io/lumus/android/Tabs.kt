package io.lumus.android

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import uniffi.lumus_core.LessonInfo
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.NoticeInfo
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.examMask

internal val LocalCaptureTime = androidx.compose.runtime.staticCompositionLocalOf<Long?> { null }

@Composable
fun now(): Long {
    LocalCaptureTime.current?.let { return it }
    val time by produceState(System.currentTimeMillis() / 1000) {
        while (true) {
            delay(60_000 - System.currentTimeMillis() % 60_000)
            value = System.currentTimeMillis() / 1000
        }
    }
    return time
}

internal fun Deadline.completionKey() = "d:$site:$id"
internal fun Deadline.snackKey() = if (site == PERSONAL) id.toString() else completionKey()
internal fun LessonInfo.completionKey() = "l:$start:$kind:$group:$name"

/** The circle of an open task: pressing it marks it handed in, with undo. */
@Composable
internal fun TaskTick(d: Deadline, palette: Map<String, Int>, model: LumusModel) {
    val personal = d.site == PERSONAL
    TickCircle(
        (if (personal) "Đánh dấu đã xong: " else "Đánh dấu đã nộp trong Lumus: ") + d.title,
        d.course.takeIf { it.isNotBlank() }?.let { subjectIndex(palette, it) }, key = d.snackKey(),
    ) {
        if (personal) model.setDone(d.id, true)
        else model.markComplete(d.completionKey(), true)
    }
}

internal fun UiState.canUndoMark(d: Deadline): Boolean =
    d.completionKey() in completed && agenda?.items.orEmpty().none {
        it.id == d.id && it.site == d.site && it.status == DeadlineStatus.SUBMITTED
    }

/** Moodle deadlines and personal tasks, as the desktop lists them together. */
fun allDeadlines(ui: UiState, now: Long): List<Deadline> {
    val today = studyDay(now)
    val personal = ui.personal.mapNotNull(::asDeadline)
        // Finished tasks drop off once their study day ends, like the desktop's list.
        .filter { it.status != DeadlineStatus.SUBMITTED || it.due > now || studyDay(it.due) == today }
    return ui.agenda?.items.orEmpty().map {
        if (it.completionKey() in ui.completed) it.copy(status = DeadlineStatus.SUBMITTED) else it
    } + personal
}

internal fun pendingSignInSites(sites: List<SiteInfo>): List<SiteInfo> =
    sites.filter { it.enabled && !it.signedIn }

internal fun deadlinesEmptyText(sites: List<SiteInfo>, hasQueryOrFilter: Boolean): String = when {
    hasQueryOrFilter -> "Không tìm thấy kết quả."
    sites.isNotEmpty() && sites.none { it.enabled } -> "Đã tắt đồng bộ Courses. Bật lại trong Cài đặt nếu cần."
    else -> "Không có hạn nộp nào sắp tới."
}

/** One compact group for the Courses sites still signed out, instead of a card each. */
fun openDeadline(model: LumusModel, d: Deadline) {
    if (d.site == PERSONAL) {
        model.editTask(d.id)
    } else {
        // The detail view shows the real Courses status even after a local checkmark.
        val original = model.ui.value.agenda?.items?.firstOrNull { it.site == d.site && it.id == d.id }
        model.go(Screen.Detail(original ?: d))
    }
}

/** The state worth a glance after a deadline's course; an open Moodle item says nothing. */
fun statusNote(d: Deadline, classroom: ClassroomData? = null): String? = when {
    d.site == CLASSROOM -> "Classroom, " + (classroom?.status?.get(d.id) ?: statusText(d.status))
    d.site == PERSONAL -> if (d.status == DeadlineStatus.SUBMITTED) "Đã xong" else "Việc cá nhân"
    d.quiz -> listOfNotNull("Bài kiểm tra", statusText(d.status).takeIf { d.status != DeadlineStatus.OPEN }).joinToString(", ")
    d.status == DeadlineStatus.OPEN -> null
    else -> statusText(d.status)
}

@Composable
internal fun CompletedRow(title: String, details: String, open: (() -> Unit)? = null, task: Deadline? = null, undo: (() -> Unit)?) {
    WorkLine(title, details, "", faded = true, onClick = open) {
        TickCircle(if (undo == null) "Đã nộp: $title" else "Hoàn tác $title", null, done = true, key = task?.snackKey(), onToggle = undo)
    }
}

@Composable
internal fun CompletedTask(d: Deadline, manual: Boolean, model: LumusModel, date: String? = null) {
    val personal = d.site == PERSONAL
    val state = when {
        personal -> "Việc cá nhân"
        manual -> "Bạn đã đánh dấu"
        d.site == CLASSROOM -> statusNote(d, LocalClassroom.current)
        else -> "Đã nộp trên Courses"
    }
    val details = listOfNotNull(date, clockText(d.due), d.course.takeIf { !personal && it.isNotBlank() }, state)
    CompletedRow(d.title, details.joinToString(", "), { openDeadline(model, d) }, d, when {
        personal -> { { model.setDone(d.id, false) } }
        manual -> { { model.markComplete(d.completionKey(), false) } }
        else -> null
    })
}

internal fun noticeHeading(kind: String, body: String): Pair<String, String> {
    val title = body.substringBefore('\n')
    val source = listOf("FIT", "HCMUS", "CTĐA", "CTDA").firstOrNull { title.startsWith("$it, ") || title.startsWith("$it · ") }
    val label = when (kind) {
        "Sắp đến hạn" -> "Nhắc hạn nộp"
        "Bài mới trên diễn đàn" -> "Diễn đàn"
        "Bài diễn đàn đã chỉnh sửa" -> "Diễn đàn, đã sửa"
        else -> kind
    }
    return (if (source == null) label else "$label, $source") to
        (if (source == null) title else title.removePrefix("$source · ").removePrefix("$source, "))
}

/** Notices on screen: those waiting out Hoàn tác are gone, and [kind] narrows to one type. */
internal fun shownNotices(items: List<NoticeInfo>, deleting: Set<NoticeInfo>, kind: String? = null) =
    items.filter { it !in deleting && (kind == null || it.kind == kind) }

@Composable
fun NoticeRow(
    n: NoticeInfo, twoCampuses: Boolean, unread: Boolean, pinned: Boolean, group: uniffi.lumus_core.NoticeGroup?,
    menu: List<MenuAction>, onClick: () -> Unit,
) {
    val body = scheduleText(n.body, twoCampuses)
    val (heading, title) = noticeHeading(n.kind, body)
    MenuRow(menu, onClick) {
        Row(Modifier.fillMaxWidth().heightIn(min = 72.dp).padding(end = RowPad)) {
            Box(Modifier.width(RowPad).padding(top = 22.dp)) {
                if (unread) Box(Modifier.size(8.dp).background(lumus.blue, RoundedCornerShape(50))
                    .semantics { contentDescription = "Chưa đọc" })
            }
            Column(Modifier.weight(1f).padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(title, style = lumusStyle(16.5f, 1.35f, -.02f, FontWeight.SemiBold), maxLines = 3, overflow = TextOverflow.Ellipsis)
                Muted(listOfNotNull("Đã ghim".takeIf { pinned }, heading, group?.sources?.size?.takeIf { it > 1 }?.let { "$it nguồn" }).joinToString(", "))
                val detail = body.lineSequence().drop(1).firstOrNull()
                if (!detail.isNullOrBlank()) Muted(detail, maxLines = 2)
                if (group != null && group.quote.isNotBlank()) Text(
                    if (group.due.isBlank()) "Kiểm tra hạn" else "Hạn ${group.due}",
                    style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold, color = lumus.ink,
                )
            }
            if (n.schoolDate() == null) Text(clockText(n.at), Modifier.padding(start = 6.dp, top = 14.dp),
                style = lumusStyle(14.5f, 1.4f, -.01f), color = lumus.ink2)
        }
    }
}

internal fun dayOf(at: Long): LocalDate = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault()).toLocalDate()

internal fun examDetails(e: ExamRow, twoCampuses: Boolean = true): String =
    listOfNotNull(e.kind, e.`class`, roomLine(e.place, twoCampuses)).filter { it.isNotEmpty() }.joinToString(", ")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExamsTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val query = searchKey(ui.query.orEmpty())
    val book = remember(ui.exams, query) {
        fun matches(e: ExamRow) = query in searchKey("${e.name} ${e.key} ${examDetails(e)} ${e.options.joinToString(" ") { it.details }}")
        ui.exams?.let { if (query.isEmpty()) it else it.copy(rows = it.rows.filter(::matches), hidden = it.hidden.filter(::matches)) }
    }
    val now = now()
    val today = dayOf(now)
    var editing by rememberSaveable { mutableStateOf<String?>(null) }
    val (scheduled, waiting) = remember(book) { book?.rows.orEmpty().partition { it.at != null } }
    var showHidden by rememberSaveable { mutableStateOf(false) }
    Refreshable(isRefreshing = ui.examsLoading, onRefresh = { model.loadExams(true) }, modifier = modifier) {
        FadingList(Modifier.fillMaxSize().page(), contentPadding = PaddingValues(bottom = 32.dp)) {
            if (ui.pdfLoading) item("plan") { Note("Đang tải PDF…") }
            if (book == null) {
                item(key = "loading") {
                    if (ui.examsLoading) {
                        Column(Modifier.padding(horizontal = Edge).padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            WorkBar(Modifier.fillMaxWidth())
                            Note("Đang tải lịch thi…")
                        }
                    } else {
                        Column(Modifier.padding(Edge)) {
                            Muted("Chưa có dữ liệu ca thi.")
                            SignInLines(ui, model) { null }
                        }
                    }
                }
                return@FadingList
            }
            if (book.refreshed > 0) item(key = "sync") {
                Muted(syncText(book.refreshed, now), Modifier.padding(horizontal = Edge, vertical = 4.dp), small = true)
            }
            if (book.login) item(key = "login") {
                Column(Modifier.padding(horizontal = Edge, vertical = 8.dp)) {
                    Text("Đăng nhập Courses để lấy lịch thi các môn bạn đang học.", style = MaterialTheme.typography.bodyMedium)
                    SignInLines(ui, model) { null }
                }
            }
            book.status?.let { status ->
                item(key = "status") {
                    Column(Modifier.padding(horizontal = Edge, vertical = 4.dp)) {
                        Muted(status)
                        if (book.retry) LinkButton({ model.loadExams(true) }, contentPadding = PaddingValues(vertical = 8.dp)) { Text("Thử lại") }
                    }
                }
            }
            if (book.rows.isEmpty() && book.hidden.isEmpty() && !ui.examsLoading && (query.isNotEmpty() || book.status == null && !book.login)) {
                item(key = "empty") { Empty(if (query.isEmpty()) "Không có lịch thi sắp tới." else "Không tìm thấy kết quả.") }
            }
            itemsIndexed(scheduled, key = { _, e -> e.key }) { i, e ->
                val at = e.at!!
                val date = dayOf(at)
                val before = scheduled.getOrNull(i - 1)?.at?.let(::dayOf)
                val open = editing == e.key
                val past = at < now
                val reduced = LocalReducedMotion.current
                val palette = rememberPalette(ui)
                Column(Modifier.animateItem()) {
                    if (date != before) SectionLine(longDay(date))
                    ExamEntry(e, "${clockText(at)}, ${countdown(at, now).lowercase()}", palette, ui.twoCampuses, past) { editing = if (open) null else e.key }
                    AnimatedVisibility(
                        visible = open,
                        enter = expandSectionEnter(reduced),
                        exit = shrinkSectionExit(reduced),
                    ) {
                        Column(Modifier.padding(horizontal = Edge)) { ExamEditor(e, model) { editing = null } }
                    }
                }
            }
            if (waiting.isNotEmpty()) {
                item(key = "waiting-h") {
                    FlatHeading("Chưa xếp ca")
                }
                item(key = "waiting") {
                    val reduced = LocalReducedMotion.current
                    Flat(waiting) { e ->
                        val open = editing == e.key
                        GroupRow(
                            e.name,
                            when {
                                e.separate -> "${e.kind}, thi riêng"
                                e.options.isEmpty() -> "${e.kind}, chưa có lịch"
                                else -> "${e.kind}, ${e.options.size} ca"
                            },
                            onClick = { editing = if (open) null else e.key },
                        ) { ExpandMark(open, "Chọn ca thi") }
                        AnimatedVisibility(
                            visible = open,
                            enter = expandSectionEnter(reduced),
                            exit = shrinkSectionExit(reduced),
                        ) {
                            ExamEditor(e, model) { editing = null }
                        }
                    }
                }
            }
            if (book.hidden.isNotEmpty()) {
                item(key = "hidden-h") {
                    Box(Modifier.flatInset()) { GroupRow(
                        "Đã ẩn",
                        "${book.hidden.size} môn",
                        onClick = { showHidden = !showHidden },
                        titleColor = MaterialTheme.colorScheme.onSurfaceVariant,
                    ) { ExpandMark(showHidden, null) } }
                }
                if (showHidden) item(key = "hidden") {
                    Column(Modifier.animateItem()) {
                        Flat(book.hidden) { e ->
                            GroupRow(e.name, e.kind, trailing = { LinkButton({ model.restoreExam(e.key) }) { Text("Hiện lại") } })
                        }
                    }
                }
            }
        }
    }
}

/** The arrow of a row that opens in place. */
@Composable
private fun ExpandMark(open: Boolean, label: String?) {
    val reduced = LocalReducedMotion.current
    val rotation by animateFloatAsState(
        targetValue = if (open) 180f else 0f,
        animationSpec = tween(motionDuration(Motion.MediumMs, reduced)),
        label = "expandMark",
    )
    Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
        Icon(
            icon("down"), if (open) "Thu gọn" else label, Modifier.size(18.dp).rotate(rotation),
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun EditExam(e: ExamRow, model: LumusModel) {
    if (e.at != null) LButton("Sửa", { model.openEdit("x:${e.key}") }, kind = Kind.Tint)
}

/** The ways to settle an exam's time: a listed session, a time of its own, or no exam. */
@Composable
fun ExamEditor(e: ExamRow, model: LumusModel, onDone: () -> Unit) {
    if (e.fixed != null) {
        Column(Modifier.padding(vertical = 4.dp)) {
            Muted(e.fixed!!, Modifier.padding(vertical = 8.dp))
            Row(Modifier.padding(vertical = 4.dp)) {
                EditExam(e, model)
                LButton("Ẩn ${e.kind.lowercase()}", { model.chooseExam(e.key, "!"); onDone() }, kind = Kind.Quiet)
            }
        }
        return
    }
    val scope = rememberCoroutineScope()
    var typed by remember(e.key) { mutableStateOf(e.typed.digits()) }
    var invalid by remember(e.key) { mutableStateOf(false) }
    Column(Modifier.padding(vertical = 4.dp)) {
        for ((at, options) in e.options.groupBy { it.at }) {
            Text(
                dueText(at), Modifier.padding(vertical = 8.dp),
                style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary,
            )
            for (o in options) {
                Row(
                    Modifier.fillMaxWidth().rowBleed().clickable { model.chooseExam(e.key, o.value); onDone() }
                        .heightIn(min = 48.dp).padding(horizontal = RowPad, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(o.details, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    if (o.first) Text("Tự khớp", Modifier.padding(start = 8.dp), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                    Icon(icon("right"), null, Modifier.padding(start = 8.dp).size(16.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
        FlowRow(Modifier.padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            EditExam(e, model)
            if (!e.separate) LButton("Thi riêng", { model.chooseExam(e.key, "@") }, kind = Kind.Quiet)
            LButton(if (e.mid) "Không thi giữa kỳ" else "Không thi cuối kỳ", { model.chooseExam(e.key, "!"); onDone() }, kind = Kind.Quiet)
            if (e.chosen) LButton(if (e.automatic) "Về ca tự khớp" else "Bỏ lựa chọn", { model.resetExam(e.key); onDone() }, kind = Kind.Quiet)
        }
        if (e.separate) {
            Row(
                Modifier.padding(bottom = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                DigitField(
                    value = typed,
                    onValueChange = { typed = it; invalid = false },
                    limit = 12,
                    format = ::examMask,
                    timeFirst = true,
                    placeholder = "hh:mm dd/mm/yyyy",
                    isError = invalid,
                    modifier = Modifier.weight(1f),
                )
                LButton("Lưu", { scope.launch { if (model.setExamTime(e.key, examMask(typed))) onDone() else invalid = true } })
            }
            if (invalid) {
                Text(
                    "Nhập giờ và ngày hợp lệ, ví dụ 09:55 20/12/2026.",
                    Modifier.padding(bottom = 12.dp),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
    }
}

/** Where a deadline stands, in words. */
internal fun statusLine(d: Deadline, classroom: ClassroomData): String = when {
    d.site == PERSONAL -> if (d.status == DeadlineStatus.SUBMITTED) "Đã xong" else "Việc cá nhân"
    d.site == CLASSROOM -> classroom.status[d.id] ?: statusText(d.status)
    d.quiz -> "Bài kiểm tra, " + statusText(d.status)
    else -> statusText(d.status).replaceFirstChar(Char::uppercaseChar)
}
