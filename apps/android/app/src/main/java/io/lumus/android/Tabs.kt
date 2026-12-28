package io.lumus.android

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import uniffi.lumus_core.ChangeAction
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import uniffi.lumus_core.LessonInfo
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.temporal.ChronoUnit
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.NewsPost
import uniffi.lumus_core.NoticeInfo
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.examMask

@Composable
fun now(): Long {
    val time by produceState(System.currentTimeMillis() / 1000) {
        while (true) {
            delay(60_000 - System.currentTimeMillis() % 60_000)
            value = System.currentTimeMillis() / 1000
        }
    }
    return time
}

internal fun Deadline.completionKey() = "d:$site:$id"
internal fun LessonInfo.completionKey() = "l:$start:$kind:$group:$name"

@Composable
internal fun CompletionTick(description: String, done: Boolean = false, onClick: () -> Unit) {
    val circle = RoundedCornerShape(50)
    Box(
        Modifier.size(48.dp).clip(circle)
            .semantics { contentDescription = description }
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        if (done) Icon(icon("done"), null, Modifier.size(24.dp), tint = MaterialTheme.colorScheme.primary)
        else Spacer(Modifier.size(22.dp).border(1.5.dp, lumus.rule, circle))
    }
}

@Composable
internal fun TaskTick(d: Deadline, model: LumusModel) {
    CompletionTick((if (d.site == PERSONAL) "Đánh dấu đã xong: " else "Đánh dấu đã nộp trong Lumus: ") + d.title) {
        if (d.site == PERSONAL) model.setDone(d.id, true)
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
private fun LazyListScope.signIn(ui: UiState, model: LumusModel) {
    val out = pendingSignInSites(ui.sites)
    if (out.isEmpty()) return
    item(key = "sign-in") {
        GroupOf(out, Modifier.padding(vertical = 8.dp)) { site ->
            val connecting = site.key in ui.connectingSites
            GroupRow(
                "Courses ${site.name}",
                sub = if (connecting) "Đang hoàn tất ở nền…" else null,
                trailing = {
                    if (connecting) LButton("Đang đồng bộ…", {}, kind = Kind.Quiet, enabled = false)
                    else LButton("Đăng nhập", { model.startLogin(site) }, kind = Kind.Tint)
                },
            )
        }
    }
}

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
internal fun CompletedRow(title: String, details: String, open: (() -> Unit)? = null, undo: (() -> Unit)?) {
    Row(
        Modifier.fillMaxWidth().then(if (open == null) Modifier else Modifier.clickable(onClick = open))
            .padding(start = 12.dp, end = if (undo == null) Gutter else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon("done"), null, Modifier.size(18.dp), tint = lumus.submitted.ink)
        Column(Modifier.weight(1f).padding(horizontal = 10.dp, vertical = 12.dp)) {
            Text(title, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Muted(details, small = true)
        }
        if (undo != null) IconButton(onClick = undo) {
            Icon(icon("undo"), "Hoàn tác $title", Modifier.size(18.dp), tint = lumus.cobalt)
        }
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
    CompletedRow(d.title, details.joinToString(", "), { openDeadline(model, d) }, when {
        personal -> { { model.setDone(d.id, false) } }
        manual -> { { model.markComplete(d.completionKey(), false) } }
        else -> null
    })
}

@Composable
fun DeadlineRow(
    d: Deadline,
    model: LumusModel,
    now: Long,
    active: Boolean,
    first: Boolean,
    last: Boolean,
    above: String? = null,
    showCourse: Boolean = true,
    manual: Boolean = false,
) {
    val done = d.status == DeadlineStatus.SUBMITTED
    if (done) {
        Column {
            if (!first) Hairline(start = Gutter)
            CompletedTask(d, manual, model, above)
        }
        return
    }
    val remain = remaining(d, now)
    TimelineRow(
        time = clockText(d.due),
        above = above,
        title = d.title,
        subtitle = listOfNotNull(d.course.takeIf { showCourse && it.isNotEmpty() }, statusNote(d, LocalClassroom.current).takeUnless { done }).joinToString(", "),
        note = nightNote(d.due),
        remain = remain,
        urgent = d.due <= now,
        active = active,
        first = first,
        last = last,
        onClick = { openDeadline(model, d) },
        marker = if (d.site == PERSONAL) CalendarKind.Personal else CalendarKind.Due,
        leading = { TaskTick(d, model) },
    )
}

@Composable
fun ExamTimeline(e: ExamRow, now: Long, active: Boolean, first: Boolean, last: Boolean, onClick: () -> Unit) {
    val at = e.at!!
    TimelineRow(
        time = clockText(at),
        title = e.name,
        subtitle = examDetails(e),
        remain = "Lịch thi", pill = lumus.urgent, accent = lumus.urgent.ink,
        active = active,
        faded = at < now,
        first = first,
        last = last,
        onClick = onClick,
    )
}

internal fun noticeHeading(kind: String, body: String): Pair<String, String> {
    val title = body.substringBefore('\n')
    val source = listOf("FIT", "HCMUS", "CTĐA", "CTDA").firstOrNull { title.startsWith("$it, ") || title.startsWith("$it · ") }
    val label = when (kind) {
        "Sắp đến hạn" -> "Nhắc hạn nộp"
        "Bài mới trên diễn đàn" -> "Diễn đàn"
        "Bài diễn đàn đã chỉnh sửa" -> "Diễn đàn · Đã sửa"
        else -> kind
    }
    return (if (source == null) label else "$label · $source") to
        (if (source == null) title else title.removePrefix("$source · ").removePrefix("$source, "))
}

@Composable
fun NoticeRow(n: NoticeInfo, unread: Boolean = false, pinned: Boolean = false, group: uniffi.lumus_core.NoticeGroup? = null, onClick: (() -> Unit)?) {
    val (heading, title) = noticeHeading(n.kind, n.body)
    val (symbol, ink) = when {
        "diễn đàn" in n.kind -> "message" to lumus.cobalt
        "hạn" in n.kind || "Hạn" in n.kind -> "clock" to lumus.pending.ink
        "thi" in n.kind -> "exam" to lumus.urgent.ink
        n.kind == "Tin trường" -> "news" to lumus.personal
        "học" in n.kind -> "today" to lumus.cobalt
        else -> "bell" to lumus.cobalt
    }
    val date = dayOf(n.at)
    val stamp = (if (date == LocalDate.now()) "" else shortDate(date) + " · ") + clockText(n.at)
    Column(
        Modifier.fillMaxWidth()
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = Gutter, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Icon(icon(symbol), null, Modifier.size(17.dp), tint = ink)
            Text(heading, Modifier.weight(1f), color = ink, style = MaterialTheme.typography.labelLarge)
            if (pinned) Icon(icon("bookmark", filled = true), "Đã ghim", Modifier.size(15.dp), tint = lumus.cobalt)
            if (unread) Box(Modifier.size(7.dp).background(lumus.cobalt, RoundedCornerShape(50))
                .semantics { contentDescription = "Chưa đọc" })
            if (n.schoolDate() == null) Muted(stamp, small = true)
        }
        Text(title, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
        if (group != null && group.sources.size > 1) Muted("${group.sources.size} nguồn", small = true)
        if (group != null && group.quote.isNotBlank()) Muted(if (group.due.isBlank()) "Kiểm tra hạn" else "Hạn ${group.due}", small = true)
        val detail = n.body.lineSequence().drop(1).firstOrNull()
        if (!detail.isNullOrBlank()) Muted(detail, small = true, maxLines = 2)
    }
}

internal fun dayOf(at: Long): LocalDate = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault()).toLocalDate()

internal fun examDetails(e: ExamRow): String =
    listOf(e.kind, e.`class`, e.place).filter { it.isNotEmpty() }.joinToString(", ")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExamsTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val query = searchKey(ui.query.orEmpty())
    val book = remember(ui.exams, query) {
        fun matches(e: ExamRow) = query in searchKey("${e.name} ${e.key} ${examDetails(e)} ${e.options.joinToString(" ") { it.details }}")
        ui.exams?.let { if (query.isEmpty()) it else it.copy(rows = it.rows.filter(::matches), hidden = it.hidden.filter(::matches)) }
    }
    val now = now()
    var editing by rememberSaveable { mutableStateOf<String?>(null) }
    val (scheduled, waiting) = remember(book) { book?.rows.orEmpty().partition { it.at != null } }
    var showHidden by rememberSaveable { mutableStateOf(false) }
    PullToRefreshBox(isRefreshing = ui.examsLoading, onRefresh = { model.loadExams(true) }, modifier = modifier) {
        FadingList(Modifier.fillMaxSize(), contentPadding = pagePadding()) {
            item("plan") {
                LButton(
                    if (ui.pdfLoading) "Đang tải PDF…" else "Kế hoạch năm học",
                    { model.schoolDocument(false) { openFile(context, it, model::notify) } },
                    kind = Kind.Tint, leading = icon("file"),
                )
            }
            if (book == null) {
                if (ui.examsLoading) item(key = "loading") {
                    Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        LinearProgressIndicator(Modifier.fillMaxWidth())
                        Note("Đang tải lịch thi…")
                    }
                }
                return@FadingList
            }
            if (book.refreshed > 0) item(key = "sync") { Summary(syncText(book.refreshed, now)) }
            if (book.login) {
                item(key = "login-note") { Banner("Đăng nhập Courses để lấy lịch thi các môn bạn đang học.") }
                signIn(ui, model)
            }
            book.status?.let { status ->
                item(key = "status") {
                    if (book.retry) Banner(status, "Thử lại", error = true) { model.loadExams(true) }
                    else Banner(status)
                }
            }
            val next = scheduled.firstOrNull { it.at!! > now }
            if (book.rows.isEmpty() && book.hidden.isEmpty() && !ui.examsLoading && (query.isNotEmpty() || book.status == null && !book.login)) {
                item(key = "empty") { Empty("exam", if (query.isEmpty()) "Không có lịch thi sắp tới." else "Không tìm thấy kết quả.") }
            }
            itemsIndexed(scheduled, key = { _, e -> e.key }) { i, e ->
                val open = editing == e.key
                val reduced = LocalReducedMotion.current
                val rotation by animateFloatAsState(
                    targetValue = if (open) 180f else 0f,
                    animationSpec = tween(motionDuration(Motion.MediumMs, reduced)),
                    label = "examChevron",
                )
                Column(Modifier.animateItem()) {
                    TimelineRow(
                        time = clockText(e.at!!),
                        above = shortDate(dayOf(e.at!!)),
                        title = e.name,
                        subtitle = examDetails(e),
                        remain = countdown(e.at!!, now), pill = lumus.urgent, accent = lumus.urgent.ink,
                        active = e == next,
                        faded = e.at!! < now,
                        first = i == 0,
                        last = i == scheduled.lastIndex && !open,
                        onClick = { editing = if (open) null else e.key },
                        trailing = {
                            Icon(
                                icon("down"), if (open) "Thu gọn" else "Đổi ca thi",
                                Modifier.padding(end = 12.dp).size(18.dp).rotate(rotation),
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        },
                    )
                    AnimatedVisibility(
                        visible = open,
                        enter = expandSectionEnter(reduced),
                        exit = shrinkSectionExit(reduced),
                    ) {
                        Group(Modifier.padding(top = 4.dp, bottom = 8.dp)) { ExamEditor(e, model) { editing = null } }
                    }
                }
            }
            if (waiting.isNotEmpty()) {
                item(key = "waiting-h") { SectionHeader("Chưa xếp ca") }
                item(key = "waiting") {
                    val reduced = LocalReducedMotion.current
                    GroupOf(waiting) { e ->
                        val open = editing == e.key
                        val rotation by animateFloatAsState(
                            targetValue = if (open) 180f else 0f,
                            animationSpec = tween(motionDuration(Motion.MediumMs, reduced)),
                            label = "waitingExamChevron",
                        )
                        GroupRow(
                            e.name,
                            when {
                                e.separate -> "${e.kind}, thi riêng"
                                e.options.isEmpty() -> "${e.kind}, chưa có lịch"
                                else -> "${e.kind}, ${e.options.size} ca"
                            },
                            onClick = { editing = if (open) null else e.key },
                        ) {
                            Icon(
                                icon("down"), if (open) "Thu gọn" else "Chọn ca thi",
                                Modifier.padding(end = 12.dp).size(18.dp).rotate(rotation),
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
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
                    val reduced = LocalReducedMotion.current
                    val rotation by animateFloatAsState(
                        targetValue = if (showHidden) 180f else 0f,
                        animationSpec = tween(motionDuration(Motion.MediumMs, reduced)),
                        label = "hiddenExamsChevron",
                    )
                    Row(
                        Modifier.fillMaxWidth().padding(top = 16.dp).clip(MaterialTheme.shapes.medium)
                            .clickable { showHidden = !showHidden }.heightIn(min = 48.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Đã ẩn", style = MaterialTheme.typography.titleMedium)
                        Muted("${book.hidden.size} môn", Modifier.padding(start = 8.dp).weight(1f), small = true)
                        Icon(
                            icon("down"), null, Modifier.padding(end = 8.dp).size(18.dp).rotate(rotation),
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                if (showHidden) item(key = "hidden") {
                    GroupOf(book.hidden, Modifier.animateItem()) { e ->
                        GroupRow(e.name, e.kind, trailing = { LButton("Hiện lại", { model.restoreExam(e.key) }, kind = Kind.Quiet) })
                    }
                }
            }
            item(key = "source") {
                LButton(
                    "Xem lịch thi gốc", { openLink(context, book.source) }, Modifier.padding(top = 16.dp),
                    kind = Kind.Tint, leading = icon("open"),
                )
            }
        }
    }
}

/** The ways to settle an exam's time: a listed session, a time of its own, or no exam. */
@Composable
fun ExamEditor(e: ExamRow, model: LumusModel, onDone: () -> Unit) {
    if (e.fixed != null) {
        Column(Modifier.padding(vertical = 4.dp)) {
            Muted(e.fixed!!, Modifier.padding(horizontal = Gutter, vertical = 8.dp))
            Row(Modifier.padding(horizontal = 8.dp, vertical = 4.dp)) {
                LButton("Ẩn ${e.kind.lowercase()}", { model.chooseExam(e.key, "!"); onDone() }, kind = Kind.Quiet)
            }
        }
        return
    }
    val scope = rememberCoroutineScope()
    var typed by remember(e.key) { mutableStateOf(TextFieldValue(e.typed.digits())) }
    var invalid by remember(e.key) { mutableStateOf(false) }
    Column(Modifier.padding(vertical = 4.dp)) {
        for ((at, options) in e.options.groupBy { it.at }) {
            Text(
                dueText(at), Modifier.padding(horizontal = Gutter, vertical = 8.dp),
                style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary,
            )
            for (o in options) {
                Row(
                    Modifier.fillMaxWidth().clickable { model.chooseExam(e.key, o.value); onDone() }
                        .heightIn(min = 48.dp).padding(horizontal = Gutter, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(o.details, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    if (o.first) Text("Tự khớp", Modifier.padding(start = 8.dp), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                    Icon(icon("right"), null, Modifier.padding(start = 8.dp).size(16.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Hairline(start = Gutter)
            }
        }
        FlowRow(Modifier.padding(horizontal = 8.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            if (!e.separate) LButton("Thi riêng", { model.chooseExam(e.key, "@") }, kind = Kind.Quiet)
            LButton(if (e.mid) "Không thi giữa kỳ" else "Không thi cuối kỳ", { model.chooseExam(e.key, "!"); onDone() }, kind = Kind.Quiet)
            if (e.chosen) LButton(if (e.automatic) "Về ca tự khớp" else "Bỏ lựa chọn", { model.resetExam(e.key); onDone() }, kind = Kind.Quiet)
        }
        if (e.separate) {
            Row(
                Modifier.padding(start = Gutter, end = Gutter, bottom = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                LumusTextField(
                    value = typed,
                    onValueChange = { typed = it.digitsOnly(12); invalid = false },
                    visualTransformation = remember { dateMask { examMask("", it) } },
                    placeholder = "hh:mm dd/mm/yyyy",
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    singleLine = true,
                    isError = invalid,
                    nested = true,
                    modifier = Modifier.weight(1f),
                )
                LButton("Lưu", { scope.launch { if (model.setExamTime(e.key, examMask("", typed.text))) onDone() else invalid = true } })
            }
            if (invalid) {
                Text(
                    "Nhập giờ và ngày hợp lệ, ví dụ 09:55 20/12/2026.",
                    Modifier.padding(start = Gutter, end = Gutter, bottom = 12.dp),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewsTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    BackHandler(enabled = ui.newsQuery.isNotEmpty()) { model.searchNews("") }
    val book = ui.news
    val posts = remember(book, ui.newsFilter, ui.newsTopic) {
        when (ui.newsFilter) {
            NewsFilter.SAVED -> book?.saved.orEmpty()
            NewsFilter.ALL -> book?.posts.orEmpty()
            NewsFilter.FOR_YOU -> book?.posts.orEmpty().filter { it.hidden == null }
        }.filter { ui.newsTopic == null || it.topic == ui.newsTopic }
        // The newest post meant for the student stands out, as on the desktop.
    }
    val featured = remember(posts) { posts.indexOfFirst { it.hidden == null } }
    val side = Modifier.padding(horizontal = Gutter)
    val listState = rememberLazyListState()
    LaunchedEffect(
        listState,
        ui.newsFilter,
        ui.newsQuery,
        ui.newsTopic,
        book?.pages,
        book?.end,
        book?.error,
        ui.newsLoading,
        ui.newsLoadingMore,
        posts.size,
    ) {
        if (ui.newsFilter != NewsFilter.SAVED &&
            ui.newsQuery.isBlank() &&
            book != null &&
            book.pages > 0u &&
            !book.end &&
            book.error == null &&
            !ui.newsLoading &&
            !ui.newsLoadingMore &&
            (posts.size >= 4 || book.pages < 5u)
        ) {
            snapshotFlow {
                val info = listState.layoutInfo
                val last = info.visibleItemsInfo.lastOrNull()?.index ?: 0
                info.totalItemsCount > 0 && last >= info.totalItemsCount - 5
            }.distinctUntilChanged().filter { it }.collect { model.moreNews() }
        }
    }
    PullToRefreshBox(isRefreshing = ui.newsLoading && book != null, onRefresh = { model.loadNews(true) }, modifier = modifier) {
        FadingList(Modifier.fillMaxSize(), state = listState, contentPadding = PaddingValues(top = 4.dp, bottom = 32.dp)) {
            item(key = "search") {
                var topicsOpen by remember { mutableStateOf(false) }
                Column(side.padding(bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Box(Modifier.weight(1f)) { SearchField(ui.newsQuery, model::searchNews, "Tìm tin trường") }
                        if (!book?.topics.isNullOrEmpty() || ui.newsTopic != null) {
                            FilledTonalIconButton(
                                onClick = { topicsOpen = true },
                                colors = IconButtonDefaults.filledTonalIconButtonColors(
                                    containerColor = if (ui.newsTopic != null) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.secondaryContainer,
                                    contentColor = if (ui.newsTopic != null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                                ),
                            ) {
                                Icon(icon("filter"), "Lọc theo chủ đề")
                            }
                        }
                    }
                    Segmented(NewsFilter.entries.map { it.label }, ui.newsFilter.ordinal, { model.filterNews(NewsFilter.entries[it]) })
                    ui.newsTopic?.let { topic ->
                        Row(
                            Modifier.fillMaxWidth().clip(MaterialTheme.shapes.medium)
                                .background(MaterialTheme.colorScheme.surfaceContainer)
                                .padding(start = 12.dp, end = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(topic, Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary)
                            IconButton(onClick = { model.topicNews(null) }) { Icon(icon("close"), "Bỏ lọc chủ đề") }
                        }
                    }
                }
                if (topicsOpen) ChoiceSheet("Chủ đề", { topicsOpen = false }) {
                    item("all") { ChoiceRow("Tất cả chủ đề", ui.newsTopic == null) { model.topicNews(null); topicsOpen = false } }
                    items(book?.topics.orEmpty(), key = { "topic-$it" }) { topic ->
                        ChoiceRow(topic, ui.newsTopic == topic) { model.topicNews(topic); topicsOpen = false }
                    }
                }
            }
            book?.error?.let {
                item(key = "error") {
                    Box(side) {
                        Banner(it, "Thử lại", error = true) {
                            if (book.pages == 0u) model.loadNews(true) else model.moreNews()
                        }
                    }
                }
            }
            book?.notice?.let { item(key = "notice") { Box(side) { Banner(it) } } }
            if (book == null) {
                item(key = "loading") {
                    Column {
                        if (ui.newsLoading) LinearProgressIndicator(side.fillMaxWidth().padding(top = 8.dp))
                        Note(if (ui.newsLoading) "Đang tải tin trường…" else "Kéo xuống để tải tin trường.")
                    }
                }
            } else if (posts.isEmpty() && !ui.newsLoading && book.error == null) {
                item(key = "empty") {
                    Empty("news", if (ui.newsFilter == NewsFilter.SAVED && ui.newsQuery.isBlank() && ui.newsTopic == null) "Chưa có tin đã lưu." else "Không tìm thấy tin phù hợp.")
                }
            }
            items(posts.size, key = { "p-" + posts[it].link }) { i ->
                Column(Modifier.animateItem()) {
                    // Hairlines part the rows, except around the highlighted one.
                    if (i > 0 && i != featured && i - 1 != featured) Hairline(Modifier.padding(start = 76.dp, end = Gutter))
                    NewsRow(posts[i], i == featured, ui.newsTopic == null, model) { openLink(context, posts[i].link) }
                }
            }
            if (ui.newsFilter != NewsFilter.SAVED && book != null) {
                if (ui.newsLoadingMore) {
                    item(key = "more-loading") {
                        Row(
                            Modifier.fillMaxWidth().padding(top = 12.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                            Text(
                                "Đang tải thêm tin cũ…",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                } else if (book.end && posts.isNotEmpty()) {
                    item(key = "end") {
                        Text(
                            "Đã hiển thị hết tin",
                            Modifier.fillMaxWidth().padding(top = 12.dp),
                            textAlign = TextAlign.Center,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else if (!book.end && book.error == null && posts.size < 4 && book.pages >= 5u && ui.newsQuery.isBlank()) {
                    item(key = "more") {
                        LButton("Tải thêm tin cũ", { model.moreNews() }, side.padding(top = 12.dp).fillMaxWidth(), Kind.Tint)
                    }
                }
            }
        }
    }
}

@Composable
private fun NewsRow(post: NewsPost, featured: Boolean, showTopic: Boolean, model: LumusModel, onOpen: () -> Unit) {
    var menu by remember { mutableStateOf(false) }
    val date = dayOf(post.day)
    val colors = MaterialTheme.colorScheme
    val accent = if (featured) colors.primary else colors.onSurfaceVariant
    Row(
        Modifier.padding(horizontal = 8.dp).fillMaxWidth().clip(MaterialTheme.shapes.medium)
            .background(if (featured) nextColor else Color.Transparent)
            .clickable(onClick = onOpen)
            .padding(start = 8.dp, top = 12.dp, bottom = 12.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Column(Modifier.widthIn(min = 48.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(
                "%02d".format(date.dayOfMonth),
                style = MaterialTheme.typography.titleLarge.copy(fontFeatureSettings = "tnum"),
                fontWeight = if (featured) FontWeight.SemiBold else FontWeight.Normal,
                color = accent,
                maxLines = 1,
                softWrap = false,
            )
            Text(
                if (date.year == LocalDate.now().year) "Thg ${date.monthValue}" else "%02d/%02d".format(date.monthValue, date.year % 100),
                style = MaterialTheme.typography.bodySmall,
                color = accent,
                maxLines = 1,
                softWrap = false,
            )
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f).padding(top = 2.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                post.title,
                fontWeight = if (featured) FontWeight.SemiBold else FontWeight.Normal,
                color = if (post.hidden != null) colors.onSurfaceVariant else colors.onSurface,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
            val why = post.hidden ?: post.reason
            if (showTopic || why != null || post.saved) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (showTopic) Icon(topicIcon(post.topic), null, Modifier.size(14.dp), tint = colors.onSurfaceVariant)
                    val caption = if (showTopic) post.topic + (why?.let { " ($it)" } ?: "") else why
                    if (caption != null) Muted(caption, Modifier.weight(1f, fill = false), small = true, maxLines = 2)
                    if (post.saved) Icon(icon("bookmark", filled = true), "Đã lưu", Modifier.size(14.dp), tint = colors.primary)
                }
            }
        }
        Box {
            IconButton(onClick = { menu = true }) {
                Icon(icon("more"), "Tuỳ chọn", Modifier.size(20.dp), tint = colors.onSurfaceVariant)
            }
            DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                DropdownMenuItem(
                    text = { Text("Nhắc tôi") },
                    leadingIcon = { Icon(icon("clock"), null, Modifier.size(20.dp)) },
                    onClick = { menu = false; model.remind(post.link) },
                )
                DropdownMenuItem(
                    text = { Text(if (post.saved) "Bỏ lưu" else "Lưu tin") },
                    leadingIcon = { Icon(icon("bookmark", filled = post.saved), null, Modifier.size(20.dp)) },
                    onClick = { menu = false; model.bookmark(post.link) },
                )
                DropdownMenuItem(
                    text = { Text(if (post.ignored) "Quan tâm lại" else "Không quan tâm") },
                    leadingIcon = { Icon(icon(if (post.ignored) "bell" else "eye-off"), null, Modifier.size(20.dp)) },
                    onClick = { menu = false; model.ignore(post.link) },
                )
            }
        }
    }
}

@Composable
fun StatusLabel(d: Deadline, classroom: ClassroomData) {
    val pill = when (d.status) {
        DeadlineStatus.SUBMITTED -> lumus.submitted
        DeadlineStatus.UNKNOWN -> lumus.urgent
        else -> lumus.pending
    }
    val text = when {
        d.site == PERSONAL -> if (d.status == DeadlineStatus.SUBMITTED) "Đã xong" else "Việc cá nhân"
        d.site == CLASSROOM -> classroom.status[d.id] ?: statusText(d.status)
        d.quiz -> "Bài kiểm tra, " + statusText(d.status)
        else -> statusText(d.status)
    }
    StatusPill(text, pill)
}
