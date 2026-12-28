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
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.unit.sp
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
import uniffi.lumus_core.PersonalTask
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

internal fun noticeHeading(kind: String, body: String): Pair<String, String> {
    val title = body.substringBefore('\n')
    val source = listOf("FIT", "HCMUS", "CTĐA", "CTDA").firstOrNull { title.startsWith("$it, ") || title.startsWith("$it · ") }
    val label = when (kind) {
        "Sắp đến hạn" -> "Nhắc hạn nộp"
        "Bài mới trên diễn đàn" -> "Diễn đàn"
        "Bài diễn đàn đã chỉnh sửa" -> "Diễn đàn · Đã sửa"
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
    n: NoticeInfo, unread: Boolean, pinned: Boolean, group: uniffi.lumus_core.NoticeGroup?,
    menu: List<MenuAction>, onClick: () -> Unit,
) {
    val (heading, title) = noticeHeading(n.kind, n.body)
    val date = dayOf(n.at)
    val stamp = if (n.schoolDate() != null) null
    else (if (date == LocalDate.now()) "" else shortDate(date) + " lúc ") + clockText(n.at)
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).padding(start = Edge, end = 8.dp)) {
        Column(Modifier.weight(1f).padding(top = 12.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (unread) Box(
                    Modifier.padding(top = 7.dp).size(8.dp).background(MaterialTheme.colorScheme.primary, RoundedCornerShape(50))
                        .semantics { contentDescription = "Chưa đọc" },
                )
                Text(
                    title,
                    style = MaterialTheme.typography.bodyLarge.copy(lineHeight = 22.sp),
                    fontWeight = if (unread) FontWeight.SemiBold else FontWeight.Normal,
                    maxLines = 3, overflow = TextOverflow.Ellipsis,
                )
            }
            Muted(listOfNotNull("Đã ghim".takeIf { pinned }, heading, stamp, group?.sources?.size?.takeIf { it > 1 }?.let { "$it nguồn" }).joinToString(", "))
            val detail = n.body.lineSequence().drop(1).firstOrNull()
            if (!detail.isNullOrBlank()) Muted(detail, maxLines = 2)
            if (group != null && group.quote.isNotBlank()) Text(
                if (group.due.isBlank()) "Kiểm tra hạn" else "Hạn ${group.due}",
                style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold, color = lumus.deadline,
            )
        }
        OverflowMenu(menu)
    }
}

internal fun dayOf(at: Long): LocalDate = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault()).toLocalDate()

internal fun examDetails(e: ExamRow): String =
    listOf(e.kind, e.`class`, e.place).filter { it.isNotEmpty() }.joinToString(", ")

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
    PullToRefreshBox(isRefreshing = ui.examsLoading, onRefresh = { model.loadExams(true) }, modifier = modifier) {
        FadingList(Modifier.fillMaxSize().page(), contentPadding = PaddingValues(bottom = 32.dp)) {
            if (ui.pdfLoading) item("plan") { Note("Đang tải PDF…") }
            if (book == null) {
                item(key = "loading") {
                    if (ui.examsLoading) {
                        Column(Modifier.padding(horizontal = Edge).padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            LinearProgressIndicator(Modifier.fillMaxWidth())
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
                        if (book.retry) TextButton({ model.loadExams(true) }, contentPadding = PaddingValues(vertical = 8.dp)) { Text("Thử lại") }
                    }
                }
            }
            if (book.rows.isEmpty() && book.hidden.isEmpty() && !ui.examsLoading && (query.isNotEmpty() || book.status == null && !book.login)) {
                item(key = "empty") { Empty("exam", if (query.isEmpty()) "Không có lịch thi sắp tới." else "Không tìm thấy kết quả.") }
            }
            itemsIndexed(scheduled, key = { _, e -> e.key }) { i, e ->
                val at = e.at!!
                val date = dayOf(at)
                val before = scheduled.getOrNull(i - 1)?.at?.let(::dayOf)
                val open = editing == e.key
                val past = at < now
                val reduced = LocalReducedMotion.current
                val red = if (past) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error
                Column(Modifier.animateItem()) {
                    if (date != before) Hairline(Modifier.padding(horizontal = Edge)) else ContentHairline()
                    GutterRow(
                        gutter = {
                            if (date != before) {
                                Column(Modifier.padding(top = 12.dp)) {
                                    Text(date.dayOfMonth.toString(), style = MaterialTheme.typography.titleLarge, color = red)
                                    Muted(shortWeekday(date), small = true)
                                    monthNote(date, before ?: today)?.let { Muted(it, small = true) }
                                }
                            }
                        },
                    ) {
                        WorkRow(
                            e.name,
                            leadText(clockText(at), red, listOf(examDetails(e), countdown(at, now).lowercase()).filter(String::isNotEmpty).joinToString(", ")),
                            { editing = if (open) null else e.key },
                            faded = past,
                            tick = { ExpandMark(open, "Đổi ca thi") },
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
            if (waiting.isNotEmpty()) {
                item(key = "waiting-h") {
                    Hairline(Modifier.padding(horizontal = Edge))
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
                    Hairline(Modifier.padding(horizontal = Edge))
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
                            GroupRow(e.name, e.kind, trailing = { TextButton({ model.restoreExam(e.key) }) { Text("Hiện lại") } })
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
    val side = Modifier.padding(horizontal = Edge)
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
        FadingList(Modifier.fillMaxSize().page(), state = listState, contentPadding = PaddingValues(top = 4.dp, bottom = 32.dp)) {
            item(key = "search") {
                var topicsOpen by remember { mutableStateOf(false) }
                Column(Modifier.padding(bottom = 4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(Modifier.padding(start = Edge, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.weight(1f)) { SearchField(ui.newsQuery, model::searchNews, "Tìm tin trường") }
                        if (!book?.topics.isNullOrEmpty() || ui.newsTopic != null) {
                            IconButton({ topicsOpen = true }) {
                                Icon(icon("filter"), "Lọc", tint = if (ui.newsTopic != null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                        }
                    }
                    // Three tabs in one row have no room to grow past this.
                    CappedFontScale(1.5f) {
                        Segmented(NewsFilter.entries.map { it.label }, ui.newsFilter.ordinal, { model.filterNews(NewsFilter.entries[it]) }, side)
                    }
                    ui.newsTopic?.let { topic -> FilterChips(listOf(topic)) { model.topicNews(null) } }
                }
                if (topicsOpen) ChoiceSheet("Lọc", { topicsOpen = false }) {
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
                    Hairline(Modifier.padding(horizontal = Edge))
                    val post = posts[i]
                    NewsRow(post, knownDue(post.link, ui.personal), ui.newsTopic == null, model) { openLink(context, post.link) }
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

/** A post's deadline is known only once the student has set a reminder for it. */
internal fun knownDue(link: String, personal: List<PersonalTask>): Long? =
    personal.filter { !it.done && it.source == link }.mapNotNull { parseDue(it.due) }.minOrNull()

@Composable
private fun NewsRow(post: NewsPost, due: Long?, showTopic: Boolean, model: LumusModel, onOpen: () -> Unit) {
    val date = dayOf(post.day)
    val colors = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onOpen).padding(start = Edge, end = 8.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Column(Modifier.weight(1f).padding(top = 12.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Muted(shortDate(date) + if (date.year == LocalDate.now().year) "" else ", ${date.year}", small = true)
            Text(
                post.title,
                style = MaterialTheme.typography.bodyLarge.copy(lineHeight = 22.sp),
                fontWeight = FontWeight.SemiBold,
                color = if (post.hidden != null) colors.onSurfaceVariant else colors.onSurface,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
            val about = listOfNotNull(post.topic.takeIf { showTopic && it.isNotEmpty() }, post.hidden ?: post.reason, "Đã lưu".takeIf { post.saved })
            if (about.isNotEmpty()) Muted(about.joinToString(", "))
            if (due != null) Text("Hạn ${dueText(due)}", style = MaterialTheme.typography.bodyMedium, color = lumus.deadline, fontWeight = FontWeight.SemiBold)
        }
        OverflowMenu(
            listOf(
                MenuAction(if (post.saved) "Bỏ lưu" else "Lưu tin", "bookmark") { model.bookmark(post.link) },
                MenuAction("Nhắc tôi", "clock") { model.remind(post.link) },
                if (post.ignored) MenuAction("Quan tâm lại", "bell") { model.ignore(post.link) }
                else MenuAction("Không quan tâm", "eye-off") { model.hideNews(post.link) },
            ),
        )
    }
}

/** Where a deadline stands, in words. */
internal fun statusLine(d: Deadline, classroom: ClassroomData): String = when {
    d.site == PERSONAL -> if (d.status == DeadlineStatus.SUBMITTED) "Đã xong" else "Việc cá nhân"
    d.site == CLASSROOM -> classroom.status[d.id] ?: statusText(d.status)
    d.quiz -> "Bài kiểm tra, " + statusText(d.status)
    else -> statusText(d.status).replaceFirstChar(Char::uppercaseChar)
}
