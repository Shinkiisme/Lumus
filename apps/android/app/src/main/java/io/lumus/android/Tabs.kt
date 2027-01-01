package io.lumus.android

import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import uniffi.lumus_core.ChangeAction
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.height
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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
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
                    nested = true,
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewsTab(ui: UiState, modifier: Modifier, model: LumusModel, search: @Composable () -> Unit, field: @Composable () -> Unit) {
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
        FadingList(Modifier.fillMaxSize().page(), state = listState, contentPadding = PaddingValues(bottom = AskRoom)) {
            item(key = "search") {
                var topicsOpen by remember { mutableStateOf(false) }
                Column(Modifier.padding(bottom = 6.dp)) {
                    ScreenHeader(Tab.NEWS.label) {
                        search()
                        HeaderAction("filter", "Lọc", dot = ui.newsTopic != null) { topicsOpen = true }
                    }
                    field()
                    if (ui.newsFilter != NewsFilter.FOR_YOU)
                        FilterChips(listOf(ui.newsFilter.label)) { model.filterNews(NewsFilter.FOR_YOU) }
                    ui.newsTopic?.let { topic -> FilterChips(listOf(topic)) { model.topicNews(null) } }
                }
                if (topicsOpen) ChoiceSheet("Lọc", { topicsOpen = false }) {
                    items(NewsFilter.entries, key = { it.name }) { filter ->
                        ChoiceRow(filter.label, filter == ui.newsFilter) { model.filterNews(filter); topicsOpen = false }
                    }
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
                    Empty(if (ui.newsFilter == NewsFilter.SAVED && ui.newsQuery.isBlank() && ui.newsTopic == null) "Chưa có tin đã lưu." else "Không tìm thấy tin phù hợp.")
                }
            }
            items(posts.size, key = { "p-" + posts[it].link }) { i ->
                Column(Modifier.animateItem()) {
                    NewsRow(posts[i], ui, model)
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

internal fun UiState.currentPost(post: NewsPost) =
    news?.posts?.firstOrNull { it.link == post.link } ?: news?.saved?.firstOrNull { it.link == post.link } ?: post

// The search index loses accents and punctuation. Read the original notice or the
// dated excerpts in the local cache. The source link always opens the whole post.
private fun NewsPost.articleText(ui: UiState, hints: List<uniffi.lumus_core.DeadlineHint>): String = when {
    ui.captureAt != null && ui.sample && link == "preview-0" ->
        "Đăng ký học phần trên Portal trước 17:00 ngày " +
            dayOf(ui.captureAt).plusDays(7).format(java.time.format.DateTimeFormatter.ofPattern("dd/MM/yyyy")) +
            ".\n\nSinh viên kiểm tra điều kiện tiên quyết trước khi đăng ký."
    ui.sample && link == "preview-0" -> "Sinh viên đăng ký trên Portal theo khung giờ của từng khoá. Kiểm tra học phí và điều kiện tiên quyết trước khi đăng ký.\n\nSau khi hết khung giờ, danh sách lớp được khoá để xếp phòng."
    ui.sample -> withoutRepeat(title, searchText).trim().removePrefix(topic).trim()
    else -> ui.inbox.items.firstOrNull { it.link == link && it.kind == "Tin trường" && it.content.isNotBlank() }
        ?.let { withoutRepeat(title, it.content) } ?: hints.map { it.quote }.distinct().joinToString("\n\n")
}

/** Who published a post, from its address, named as the desktop names them. */
internal fun newsSource(link: String): String {
    val host = runCatching { java.net.URI(link).host }.getOrNull()?.lowercase()?.removePrefix("www.") ?: return ""
    return when (host.removeSuffix(".hcmus.edu.vn")) {
        "hcmus.edu.vn" -> "HCMUS"
        "ctsv" -> "CTSV"
        "ktdbcl" -> "Khảo thí"
        "ctda" -> "CTĐA"
        "fit" -> "Khoa CNTT"
        "math" -> "Khoa Toán – Tin học"
        "phys", "oceanology", "vlhn-hcmus.com" -> "Khoa Vật lý"
        "fetel" -> "Khoa ĐTVT"
        "mst" -> "Khoa KH&CN Vật liệu"
        "chemistry" -> "Khoa Hóa học"
        "fbb" -> "Khoa Sinh học"
        "geology" -> "Khoa Địa chất"
        "environment" -> "Khoa Môi trường"
        "fis" -> "Khoa KH Liên ngành"
        else -> ""
    }
}

/** Days left on a deadline worth a line in the list: today up to two weeks away, else nothing. */
internal fun listDays(due: LocalDate?, today: LocalDate): Long? =
    due?.let { ChronoUnit.DAYS.between(today, it) }?.takeIf { it in 0..14 }

/** A post's text with a blank line between paragraphs, and numbered items written inline set apart. */
internal fun readableBody(text: String): String = text
    .replace(Regex("""(?<=[:;.])[ \t]+(?=\d{1,2}[.)] )"""), "\n")
    .lines().map(String::trim).filter(String::isNotEmpty).joinToString("\n\n")

private fun NewsPost.byline(today: LocalDate, sample: Boolean, detail: Boolean = false): String {
    val date = dayOf(day)
    val posted = when (date) {
        today -> "hôm nay"
        today.minusDays(1) -> "hôm qua"
        else -> shortDate(date) + if (date.year == today.year) "" else "/${date.year}"
    }
    val source = if (sample && link == "preview-0") "Phòng Đào tạo" else newsSource(link)
    return listOfNotNull(source.takeIf(String::isNotEmpty), posted, (hidden ?: reason).takeIf { detail }, "đã lưu".takeIf { detail && saved }).joinToString(", ").replaceFirstChar(Char::uppercaseChar)
}

@Composable
private fun NewsPost.hints(sample: Boolean, today: LocalDate): List<uniffi.lumus_core.DeadlineHint> {
    if (sample) return emptyList()
    val hints by produceState(emptyList<uniffi.lumus_core.DeadlineHint>(), link, searchText, today) {
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
            try {
                uniffi.lumus_core.newsReminder(link).hints
            } catch (_: uniffi.lumus_core.LumusException) { emptyList() }
        }
    }
    return hints
}

private fun NewsPost.reminderDate(ui: UiState, today: LocalDate, hints: List<uniffi.lumus_core.DeadlineHint>): LocalDate? {
    knownDue(link, ui.personal)?.let { return dayOf(it) }
    if (ui.sample) return today.plusDays(7).takeIf { link == "preview-0" }
    val hint = hints.filterNot { it.expired }.singleOrNull() ?: return null
    return runCatching { LocalDate.parse(hint.date, java.time.format.DateTimeFormatter.ofPattern("dd/MM/uuuu")) }.getOrNull()
}

@Composable
private fun PostDate(date: LocalDate, size: Int = 72) {
    Column(Modifier.widthIn(min = size.dp).heightIn(min = (size + 4).dp).background(lumus.blues, RoundedCornerShape(15.dp))
        .padding(horizontal = 4.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        Text("Tháng ${date.monthValue}", color = lumus.blue, style = lumusStyle(12.5f, 1.4f, -.01f, FontWeight.Medium))
        Text(date.dayOfMonth.toString(), color = lumus.blue, style = lumusStyle(27f, 1.2f, -.03f, FontWeight.SemiBold))
    }
}

internal fun postActions(post: NewsPost, model: LumusModel, missed: () -> Unit) = listOf(
    MenuAction(if (post.saved) "Bỏ lưu" else "Lưu tin", "bookmark") { model.bookmark(post.link) },
    MenuAction("Nhắc tôi", "clock") { model.remind(post.link) },
    MenuAction("Lumus bỏ sót điều gì?", "message", missed),
    if (post.ignored) MenuAction("Quan tâm lại", "bell") { model.ignore(post.link) }
    else MenuAction("Không quan tâm", "eye-off") { model.hideNews(post.link) },
)

@Composable
private fun NewsPost.MissedReport(body: String) = InlineReport(
    Correction(uniffi.lumus_core.AiPlace.MISSED, link, "$title\n$body", link = link),
    Modifier.padding(horizontal = Edge), "Lumus bỏ sót điều gì?", opened = true,
)

@Composable
private fun NewsRow(post: NewsPost, ui: UiState, model: LumusModel) {
    val today = dayOf(now())
    val hints = post.hints(ui.sample, today)
    val due = post.reminderDate(ui, today, hints)
    val days = listDays(due, today)
    val date = due.takeIf { days != null }
    var missed by rememberSaveable(post.link) { mutableStateOf(false) }
    MenuRow(postActions(post, model) { missed = true }, { model.go(Screen.Article(post)) }) {
        Row(Modifier.fillMaxWidth().padding(horizontal = RowPad, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically) {
            if (date != null) {
                PostDate(date)
                Spacer(Modifier.width(16.dp))
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (date == null) 2.dp else 4.dp)) {
                Text(wide(post.title, -.02f), style = if (date != null) lumusStyle(19f, 1.28f, -.026f, FontWeight.SemiBold)
                    else lumusStyle(17f, 1.32f, -.02f, FontWeight.SemiBold),
                    color = if (post.hidden != null) lumus.ink2 else lumus.ink, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Muted(post.byline(today, ui.sample))
                if (days != null) Text(if (days == 0L) "Hôm nay" else "còn $days ngày",
                    color = lumus.blue, style = lumusStyle(15f, 1.4f, -.01f, FontWeight.SemiBold))
            }
        }
    }
    if (missed) post.MissedReport(post.articleText(ui, hints))
}

/** How many blocks a long article opens with; a table is never cut. */
internal fun openingBlocks(body: List<uniffi.lumus_core.NewsBlock>): Int {
    var read = 0
    return body.indexOfFirst { block ->
        val full = read > 600
        read += block.text.length + block.rows.sumOf { row -> row.sumOf { it.text.length } }
        full
    }.takeIf { it >= 0 } ?: body.size
}

@Composable
private fun NewsBlockView(block: uniffi.lumus_core.NewsBlock, scale: Float, room: Float) {
    if (block.rows.isEmpty()) {
        Row(Modifier.padding(top = if (block.item) 4.dp else 10.dp)) {
            if (block.item) Text("•", Modifier.width(18.dp), color = lumus.ink2, style = lumusStyle(17f, 1.55f, -.012f))
            ArticleText(block.text, null, lumusStyle(17f, 1.55f, -.012f))
        }
        return
    }
    val widths = block.widths.map { it.toInt() }
    // Columns that need more than the screen keep their words whole and slide sideways.
    val wide = widths.sum() > room + widths.size
    Column(
        Modifier.padding(vertical = 14.dp).then(
            if (wide) Modifier.horizontalScroll(rememberScrollState()).width((widths.sum() * scale).dp) else Modifier.fillMaxWidth()
        ),
    ) {
        block.rows.forEachIndexed { i, row ->
            var at = 0
            Row(if (i == 0) Modifier.fillMaxWidth().background(lumus.soft, RoundedCornerShape(10.dp)) else Modifier.fillMaxWidth()) {
                for (cell in row) {
                    val share = widths.subList(at, at + cell.span.toInt()).sum()
                    at += cell.span.toInt()
                    // The first row names the columns; one cell across them all names a group of rows.
                    val heading = i == 0 || cell.span.toInt() == widths.size
                    Column(Modifier.weight(share.toFloat())) {
                        if (i > 1 && !cell.joined) Box(Modifier.fillMaxWidth().height(1.dp).background(lumus.line))
                        Box(Modifier.padding(horizontal = 8.dp, vertical = 8.dp)) {
                            ArticleText(cell.text, null, lumusStyle(15f, 1.45f, -.01f, if (heading) FontWeight.SemiBold else FontWeight.Normal))
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun Article(post: NewsPost, ui: UiState, modifier: Modifier, model: LumusModel, missed: Boolean) {
    val context = LocalContext.current
    val today = dayOf(now())
    val hints = post.hints(ui.sample, today)
    val date = post.reminderDate(ui, today, hints)
    // On a low screen the button scrolls with the text instead of holding a third of it.
    val low = LocalConfiguration.current.screenHeightDp < 480
    @Composable fun original() = Pill("Mở bài gốc", { if (!ui.sample) openLink(context, post.link) else model.notify("Tin mẫu không có bài gốc.") },
        Modifier.padding(horizontal = Edge, vertical = 8.dp).fillMaxWidth())
    Column(modifier.page()) {
        FadingColumn(Modifier.weight(1f), contentPadding = PaddingValues(top = 10.dp, bottom = 24.dp)) {
            Column(Modifier.padding(horizontal = Edge)) {
                Text(wide(post.title, -.03f), style = lumusStyle(28f, 1.24f, -.03f, FontWeight.SemiBold))
                Text(post.byline(today, ui.sample, detail = true), Modifier.padding(top = 6.dp, bottom = 20.dp),
                    color = lumus.ink2, style = MaterialTheme.typography.bodyLarge)
            }
            if (missed) post.MissedReport(post.articleText(ui, hints))
            Column(Modifier.padding(horizontal = Edge), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                val stacked = LocalDensity.current.fontScale > 1.2f
                @Composable fun remind() = Pill("Nhắc tôi", { model.remind(post.link) }, primary = true, height = 46.dp)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    if (date != null) {
                        PostDate(date, 64)
                        Column(Modifier.weight(1f)) {
                            Text(longDay(date), style = MaterialTheme.typography.titleMedium)
                            val days = ChronoUnit.DAYS.between(today, date)
                            if (days > 0) Muted("còn $days ngày")
                        }
                    }
                    if (!stacked) remind()
                }
                if (stacked) remind()
                val scale = LocalDensity.current.fontScale
                val room = (LocalConfiguration.current.screenWidthDp - 2 * Edge.value) / scale
                val article by produceState(emptyList<uniffi.lumus_core.NewsBlock>(), post.link, post.searchText, room) {
                    value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { uniffi.lumus_core.newsArticle(post.link, room) }
                }
                val body = article.ifEmpty {
                    readableBody(post.articleText(ui, hints)).split("\n\n").filter(String::isNotBlank)
                        .map { uniffi.lumus_core.NewsBlock(it, false, emptyList(), emptyList()) }
                }
                var all by rememberSaveable(post.link) { mutableStateOf(false) }
                val opening = if (all) body.size else openingBlocks(body)
                if (body.isNotEmpty()) Column {
                    for (block in body.take(opening)) NewsBlockView(block, scale, room)
                    if (opening < body.size) LButton("Đọc hết", { all = true }, kind = Kind.Quiet)
                }
                else Muted("Mở bài gốc để đọc nội dung.")
            }
            if (low) original()
        }
        if (!low) original()
    }
}

/** Where a deadline stands, in words. */
internal fun statusLine(d: Deadline, classroom: ClassroomData): String = when {
    d.site == PERSONAL -> if (d.status == DeadlineStatus.SUBMITTED) "Đã xong" else "Việc cá nhân"
    d.site == CLASSROOM -> classroom.status[d.id] ?: statusText(d.status)
    d.quiz -> "Bài kiểm tra, " + statusText(d.status)
    else -> statusText(d.status).replaceFirstChar(Char::uppercaseChar)
}
