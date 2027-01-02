package io.lumus.android

import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalConfiguration
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.distinctUntilChanged
import androidx.compose.runtime.snapshotFlow
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.foundation.layout.*
import androidx.compose.ui.Alignment
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import uniffi.lumus_core.CommandCard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.lumus_core.*
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.time.format.ResolverStyle

private val dayFormat = DateTimeFormatter.ofPattern("dd/MM/uuuu").withResolverStyle(ResolverStyle.STRICT)

internal fun referenceDay(value: String): String? = if (value.isBlank()) ""
    else runCatching { LocalDate.parse(value.trim(), dayFormat).toString() }.getOrNull()

internal fun displayDate(value: String) =
    runCatching { LocalDate.parse(value).format(dayFormat) }.getOrDefault("")

/** "11:00, 06/01/2027", as the desktop heads a scan result. */
internal fun scanWhen(date: String, time: String): String {
    val day = displayDate(date)
    return when {
        day.isEmpty() && time.isBlank() -> "Chưa rõ ngày"
        day.isEmpty() -> "$time, chưa rõ ngày"
        time.isBlank() -> day
        else -> "$time, $day"
    }
}

internal fun InsightRow.taskDraft(course: String): PersonalTask =
    blankTask("$time ${displayDate(date)}".trimStart()).copy(
        title = title, course = course.trim(), note = quote,
    )

internal fun edgeAiStatus(enabled: Boolean, ready: Boolean?): String = when {
    !enabled -> "Đã tắt AI. Chỉ dùng quy tắc trên máy."
    ready == null -> "Đang kiểm tra mô hình trên máy…"
    !ready -> "Mô hình chưa sẵn sàng. Chỉ dùng quy tắc trên máy."
    else -> "Dùng mô hình và quy tắc trên máy. Không gửi nội dung ra ngoài."
}

@Composable
private fun edgeAiEnabled() = (LocalContext.current.applicationContext as LumusApp).edgeAiEnabled

@Composable
internal fun Requirements(d: Deadline, sample: Boolean, review: SubmitReview? = null) {
    val edgeAi = edgeAiEnabled()
    var rows by remember(d, sample, review, edgeAi) { mutableStateOf(emptyList<String>()) }
    LaunchedEffect(d, sample, review, edgeAi) {
        rows = withContext(Dispatchers.Default) {
            runCatching {
                val extra = if (sample) emptyList() else attachedRequirements(d.site, d.id)
                val text = (extra + d.description).joinToString("\n")
                (review?.checklist(text) ?: checkRequirements(text, emptyList())).map { line ->
                    if (extra.any { line.contains(it) }) "Từ Quét: $line" else line
                }
            }.getOrDefault(emptyList())
        }
    }
    if (rows.isNotEmpty()) Column {
        Hairline()
        Column(Modifier.padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Kiểm tra bài nộp", style = MaterialTheme.typography.titleMedium)
            rows.forEach { Text(it, style = MaterialTheme.typography.bodyMedium) }
            Muted("Hãy đối chiếu với yêu cầu gốc trước khi nộp.", small = true)
            InlineReport(Correction(AiPlace.SUBMISSION, d.completionKey(), rows.joinToString("\n")))
        }
    }
}

private data class Suggestion(val row: InsightRow, val notice: NoticeInfo? = null, val assignment: Deadline? = null)

private fun Suggestion.key(): String {
    val source = notice?.let(::noticeKey) ?: "${assignment?.site}:${assignment?.id}"
    return "$source:${row.date}:${row.time}:${row.title}:${row.quote}"
}

internal fun NoticeInfo.analysisDate(): LocalDate? = when (kind) {
    "Tin trường" -> schoolDate()
    "Bài diễn đàn đã chỉnh sửa", "Bài tập mới" -> null // Discovery time is not the original posting time.
    else -> dayOf(at)
}

// Unlike ordinary deadline alerts, new assignments without a due date
// have only the course on the metadata line.
private val officialDue = Regex("""(?: · |, )\d{2}:\d{2} ngày \d{2}/\d{2}""")

internal fun NoticeInfo.undatedAssignment() =
    kind == "Bài tập mới" && !officialDue.containsMatchIn(body.substringAfter('\n', ""))

private fun Suggestion.course(): String {
    assignment?.let { return it.course }
    val n = notice ?: return ""
    val meta = n.body.lines().getOrNull(1).orEmpty()
    return when {
        n.undatedAssignment() -> meta
        "diễn đàn" in n.kind -> meta.substringBeforeLast(", ", "")
        else -> ""
    }
}

// The card is a lazy list item: without this, every scroll back reads every notice again.
private val readings = Memo<Pair<String, String>, List<InsightRow>>(128) { (text, posted) -> analyzeText(text, posted) }

private fun findSuggestions(ui: UiState): List<Suggestion> {
    val now = LocalDateTime.now()
    val today = now.toLocalDate().toString()
    val clock = now.format(DateTimeFormatter.ofPattern("HH:mm"))
    val fromInbox = ui.inbox.items.asSequence()
        .filter { "diễn đàn" in it.kind || it.kind == "Tin trường" || it.undatedAssignment() }
        .distinctBy { it.link.ifBlank { noticeKey(it) } }.take(40)
        .flatMap { n ->
            val day = n.analysisDate()
            readings[(n.body.substringBefore('\n') + "\n" + n.content).take(16000) to day?.toString().orEmpty()]
                .map { Suggestion(it, notice = n) }
        }
    val fromItems = ui.agenda?.items.orEmpty().asSequence()
        .filter { canSubmit(it.site, it.quiz) && it.status != DeadlineStatus.SUBMITTED && it.completionKey() !in ui.completed }
        .take(40).flatMap { d ->
            readings[d.description.take(16000) to ""].filter { row ->
                val due = d.real ?: d.due
                row.date.isNotEmpty() && (row.date != dayOf(due).toString() ||
                    row.time.isNotEmpty() && row.time != clockText(due))
            }.map { Suggestion(it, assignment = d) }
        }
    return (fromInbox + fromItems).filter { s ->
        val row = s.row
        row.kind == "task" && (row.date > today ||
            (row.date == today && (row.time.isEmpty() || row.time > clock))) &&
            ui.personal.none { it.note == row.quote && it.course == s.course() }
    }.distinctBy { listOf(it.row.quote, it.row.date, it.row.time, it.course()) }
        .filter { ui.sample || !insightDismissed(it.key()) }
        .sortedWith(compareBy({ it.row.date }, { it.row.time }))
        .take(12).toList()
}

@Composable
internal fun IntelligenceToday(ui: UiState, model: LumusModel) {
    key(ui.inbox.items, ui.agenda, ui.personal, ui.completed, ui.sample, edgeAiEnabled()) {
        val scope = rememberCoroutineScope()
        var hints by remember { mutableStateOf(emptyList<Suggestion>()) }
        var expanded by remember { mutableStateOf(false) }
        LaunchedEffect(Unit) {
            hints = withContext(Dispatchers.Default) { runCatching { findSuggestions(ui) }.getOrDefault(emptyList()) }
        }
        if (hints.isNotEmpty()) Column(Modifier.padding(horizontal = Edge).padding(top = 14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Việc có thể bạn bỏ sót", Modifier.weight(1f), style = MaterialTheme.typography.titleSmall)
                if (hints.size > 1) LButton(if (expanded) "Thu gọn" else "Xem tất cả", { expanded = !expanded }, kind = Kind.Quiet)
            }
            for (s in hints.take(if (expanded) hints.size else 1)) {
                val row = s.row
                val report = Correction(AiPlace.DEADLINE, s.key(), "${row.title} ${row.date} ${row.time}\n${row.quote}", "đề xuất",
                    s.notice?.takeIf { it.kind == "Tin trường" }?.link.orEmpty())
                Column(
                    Modifier.fillMaxWidth().rowBleed().clickable { model.go(Screen.Task(row.taskDraft(s.course()), suggestion = report)) }
                        .heightIn(min = 48.dp).padding(horizontal = RowPad, vertical = 6.dp),
                ) {
                    Text(row.title)
                    Muted(listOf(displayDate(row.date), row.time, s.course()).filter { it.isNotBlank() }.joinToString(", "))
                    s.assignment?.let { Muted("Hạn trên Courses: ${dueText(it.real ?: it.due)}") }
                    if (row.quote.isNotBlank()) Muted(row.quote, maxLines = 3)
                }
                InlineReport(report)
                Row {
                    LButton("Xem nguồn", {
                        s.notice?.let { model.go(Screen.Reader(it)) }
                        s.assignment?.let { openDeadline(model, it) }
                    }, kind = Kind.Quiet)
                    LButton("Bỏ qua", {
                        scope.launch {
                            if (ui.sample || withContext(Dispatchers.IO) { dismissInsight(s.key()) }) {
                                hints = hints - s
                                model.offerCorrection(report)
                            }
                            else model.notify("Chưa lưu được lựa chọn.")
                        }
                    }, kind = Kind.Quiet)
                }
            }
            Hairline()
        }
    }
}

@Composable
internal fun IntelligenceScreen(screen: Screen.Assistant, ui: UiState, model: LumusModel, modifier: Modifier) {
    if (screen.ask) {
        Conversation(screen, ui, model, modifier)
        return
    }
    var text by screen.input
    var posted by screen.posted
    var course by screen.course
    var requested by screen.analyze
    FadingColumn(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (ui.incoming != null) LButton("Mở nội dung vừa chia sẻ", model::openIncoming, kind = Kind.Tint)
        LumusTextField(
            text,
            { requested = false; text = it.take(16000) },
            Modifier.fillMaxWidth(),
            enabled = screen.imagePending.value == null,
            label = "Nội dung thông báo",
            placeholder = "Dán văn bản hoặc chọn ảnh",
            minLines = 3,
            maxLines = 7,
        )
        ImageInput(screen)
        if (text.length >= 16000) Muted("Chỉ đọc 16.000 ký tự đầu.")
        val date = referenceDay(posted)
        if (text.isNotBlank() || posted.isNotBlank() || course.isNotBlank()) {
            DigitField(
                posted,
                { requested = false; posted = dateText(it) },
                8, ::dateText,
                Modifier.fillMaxWidth(),
                isError = date == null,
                label = "Ngày đăng",
                placeholder = "dd/mm/yyyy",
                supportingText = when {
                    date == null -> "Nhập ngày hợp lệ theo dạng dd/mm/yyyy."
                    date.isBlank() -> "Dùng để tính các mốc như “mai” và “tuần sau”."
                    else -> null
                },
            )
            LumusTextField(
                course,
                { course = it.take(120) },
                Modifier.fillMaxWidth(),
                singleLine = true,
                label = "Môn học (nếu có)",
                placeholder = "Nhập mã hoặc tên môn",
            )
        }
        if (text.isNotBlank() && date != null) key(text, date, edgeAiEnabled()) {
            var failed by remember { mutableStateOf(false) }
            var empty by remember { mutableStateOf(false) }
            // Only imported text and completed OCR open automatically. Never
            // interrupt typing or reopen the result when returning to edit.
            if (requested && ui.screen === screen) {
                Muted("Đang đọc…")
                LaunchedEffect(screen) {
                    val source = text
                    val results = withContext(Dispatchers.Default) {
                        runCatching { analyzeText(source, date) }.getOrNull()
                    }
                    if (!requested || source != text || model.ui.value.screen !== screen) return@LaunchedEffect
                    requested = false
                    failed = results == null
                    empty = results?.isEmpty() == true
                    if (!results.isNullOrEmpty()) model.go(Screen.ScanReview(results, course.trim(), date))
                }
            } else {
                if (failed) Muted("Chưa đọc được nội dung. Hãy thử lại.")
                if (empty) Muted("Chưa nhận diện được việc. Bạn có thể sửa nội dung hoặc thêm thủ công.")
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    LButton("Phân tích", { requested = true }, kind = Kind.Tint, leading = icon("scan"))
                    if (empty) LButton("Thêm việc", { model.newTask() }, kind = Kind.Quiet)
                }
            }
        }
    }
}

@Composable
internal fun ScanReviewScreen(screen: Screen.ScanReview, ui: UiState, model: LumusModel, modifier: Modifier) {
    val results = screen.rows
    val course = screen.course
    val date = screen.posted
    FadingColumn(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (course.isNotBlank()) Text(course, style = MaterialTheme.typography.headlineSmall)
        Muted(if (date.isBlank()) "Chưa có ngày đăng" else "Đăng ngày ${displayDate(date)}")
        results.filter { it.kind != "requirement" }.forEach { row ->
            val saved = ui.personal.any { it.note == row.quote && it.title == row.title }
            ScanCard(when (row.kind) {
                "off" -> "Nghỉ học"
                "makeup" -> "Học bù"
                "online" -> "Học trực tuyến"
                "room" -> "Đổi phòng"
                else -> "Việc cần làm"
            }, row) {
                if (row.kind != "task") ScheduleSuggestion(row, course, date, model, ui.sample)
                if (saved) Muted("Đã lưu việc")
                else LButton("Xem và thêm việc", { model.go(Screen.Task(row.taskDraft(course))) })
            }
        }
        for (row in results.filter { it.kind == "requirement" }) {
            RequirementLink(row, ui, model)
        }
        LButton("Sửa nội dung quét", { model.goBack() }, Modifier.rowBleed(TextPad), kind = Kind.Quiet)
    }
}

/** One thing a scan found, in the desktop's order: what, when, the words, what to do, then the report. */
@Composable
private fun ScanCard(what: String, row: InsightRow, actions: @Composable ColumnScope.() -> Unit) {
    Group {
        Column(Modifier.padding(vertical = Gutter), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Muted(what)
            Text(scanWhen(row.date, row.time), style = lumusStyle(18f, 1.4f, -.014f, FontWeight.Bold))
            Text(row.quote)
            actions()
            InlineReport(Correction(AiPlace.SCAN, "${row.hashCode()}", "${row.title} ${row.date} ${row.time}\n${row.quote}"), muted = true)
        }
    }
}

@Composable
private fun ScheduleSuggestion(row: InsightRow, course: String, date: String, model: LumusModel, sample: Boolean) {
    if (sample || course.isBlank() || row.date.isBlank() || date.isBlank()) {
        Muted("Nhập ngày đăng và đúng tên hoặc mã môn để khớp lịch. Bạn cũng có thể thêm nhắc riêng.")
        return
    }
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var added by remember(row, course, date) { mutableStateOf(false) }
    if (added) Muted("Đã chuyển đến Hôm nay để bạn duyệt.")
    else LButton("Đề xuất đổi lịch", {
        busy = true
        scope.launch {
            added = withContext(Dispatchers.IO) { proposeScan(course.trim(), row.quote, date) }
            busy = false
            if (added) model.syncChanges()
            else model.notify("Chưa khớp được buổi học hoặc đã có đề xuất. Hãy kiểm tra lịch.")
        }
    }, enabled = !busy)
}

@Composable
private fun RequirementLink(row: InsightRow, ui: UiState, model: LumusModel) {
    val scope = rememberCoroutineScope()
    var picking by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var linked by remember { mutableStateOf<Deadline?>(null) }
    ScanCard("Yêu cầu nộp bài", row) {
            if (linked != null) Muted("Đã gắn vào ${linked?.title}")
            else if (!ui.sample) {
                val choices = ui.agenda?.items.orEmpty().filterNot { !canSubmit(it.site, it.quiz) || it.status == DeadlineStatus.SUBMITTED }
                if (choices.isEmpty()) Muted("Chưa có bài để gắn yêu cầu.")
                else LButton(if (picking) "Huỷ chọn" else "Gắn yêu cầu vào bài…", { picking = !picking }, kind = Kind.Tint)
                if (picking && !busy) choices.forEach { d ->
                    GroupRow(d.title, "${d.course} (${d.site})", onClick = {
                        busy = true
                        scope.launch {
                            if (withContext(Dispatchers.IO) { attachRequirement(d.site, d.id, row.quote) }) linked = d
                            else model.notify("Không lưu được yêu cầu.")
                            busy = false
                        }
                    }, chevron = true)
                }
            }
    }
}

/** A marked deadline is named with both its times. */
internal fun bothDue(d: Deadline) = d.real?.let { "Mốc của bạn ${dueText(d.due)}, hạn thật ${dueText(it)}" } ?: dueText(d.due)

internal data class Answer(val fact: StudyFact, val label: String, val detail: String,
    val deadline: Deadline? = null, val link: String? = null, val examKey: String? = null, val lessonCode: String = "", val notice: NoticeInfo? = null) {
    val course get() = deadline?.course ?: if (fact.kind == "lesson" || fact.kind == "exam") label else ""
}

// allDeadlines marks completed rows as submitted for display. Only Courses confirms a submission.
internal fun UiState.answerKind(d: Deadline): String = when {
    d.site == PERSONAL -> if (d.status == DeadlineStatus.SUBMITTED) "done" else "personal"
    canUndoMark(d) -> "done"
    d.status == DeadlineStatus.PENDING -> "unknown"
    else -> d.status.name.lowercase()
}

private val groupMarker = Regex("""\b(cac nhom|moi nhom|bai nhom|dai dien nhom|nhom truong)\b""")

internal fun Deadline.hasGroupMarker() = team ||
    groupMarker.containsMatchIn(searchKey("$title $description"))

internal fun <T> answerMatches(source: List<T>, indices: List<UInt>): List<T> =
    indices.mapNotNull { source.getOrNull(it.toInt()) }

internal fun sameChatRecord(before: StudyFact, current: StudyFact) =
    before.kind == current.kind && before.date == current.date && before.time == current.time &&
        before.text.substringBefore('\n') == current.text.substringBefore('\n')

internal fun ChatPlan.matchesCourse(name: String, lessonCode: String = ""): Boolean = when {
    course.isEmpty() -> true
    lessonCode.isNotEmpty() && courseCode.isNotEmpty() -> lessonCode.equals(courseCode, ignoreCase = true)
    else -> name in courseNames
}

internal fun Answer.sameSource(other: Answer): Boolean =
    deadline?.completionKey() == other.deadline?.completionKey() &&
        link == other.link && examKey == other.examKey && lessonCode == other.lessonCode &&
        course == other.course && sameChatRecord(fact, other.fact)

private fun answerRows(question: String, ui: UiState, today: LocalDate, prior: ChatTurn?, pending: String): ChatTurn {
    if (pending.isEmpty()) {
        val asked = contextualQuestion(question, prior?.kind.orEmpty(), prior?.query.orEmpty())
        chatTell(asked, ui.sample)?.let { return ChatTurn(question, it, emptyList(), kind = "told", query = asked) }
    }
    val previous = prior?.rows.orEmpty()
    val deadlines = allDeadlines(ui, System.currentTimeMillis() / 1000)
    val names = (deadlines.map { it.course } + ui.todaySubjects).distinct()
    val now = LocalDateTime.now().withSecond(0).withNano(0).toString()
    val examBook = ui.exams ?: if (!ui.sample) runCatching { cachedExams() }.getOrNull() else null
    val exams = examBook?.rows.orEmpty().filter { it.at != null }.associate { it.key to it.name }
    val codes = ui.subjects?.subjects.orEmpty().filterNot { it.closed }.associate { it.name to it.listCode }
    val plan = studyChatTurn(question, prior?.kind.orEmpty(), prior?.query.orEmpty(),
        previous.map { it.course }, pending, prior?.course.orEmpty(), ui.sample, names, codes, exams)
    if (plan.prompt.isNotEmpty()) return ChatTurn(question, plan.prompt, emptyList(), pending.ifEmpty { question })
    val input = plan.query
    val kind = plan.kind
    val pick = plan.pick?.let { previous.getOrNull(it.toInt()) }
    val scope = when {
        pick?.deadline != null -> setOf(pick.deadline.completionKey())
        plan.follow -> previous.mapNotNull { it.deadline?.completionKey() }.toSet()
        else -> emptySet()
    }
    if (kind == "unsupported") return ChatTurn(question, chatReply(input, kind, 0u, "", "", "", false), emptyList())
    var newsWarning: String? = null
    val facts = buildList {
        if (kind == "news" || kind == "search") {
            // A search in the news tab must not constrain chat.
            val book = if (ui.sample) ui.news else {
                val cache = cachedNews("")
                if (cache.posts.isEmpty() && !ui.newsLoading && cache.pages == 0u)
                    runCatching { news(false, "") }.getOrElse {
                        newsWarning = "Không tải được Tin trường. Bạn thử lại khi có mạng nhé."
                        cache
                    }
                else cache
            }
            if (book?.error != null) newsWarning = "Không tải được tin mới. Mình chỉ kiểm tra được dữ liệu đã lưu."
            else if (ui.newsLoading && book?.posts.isNullOrEmpty()) newsWarning = "Tin trường đang cập nhật. Bạn thử lại sau một lát nhé."
            for (p in (book?.posts.orEmpty() + book?.saved.orEmpty()).filter { it.hidden == null }.distinctBy { it.link }) {
                val day = dayOf(p.day).toString()
                add(Answer(StudyFact("news", p.searchText, day, ""), p.title, displayDate(day), link = p.link))
            }
            if (kind == "news") return@buildList
        }
        if (kind == "inbox" || kind == "search") {
            for (notice in ui.inbox.items) {
                val title = notice.kind + ", " + scheduleText(notice.body.substringBefore('\n'), ui.twoCampuses)
                val text = ("$title\n" + notice.body + "\n" + notice.content).take(16000)
                add(Answer(StudyFact("inbox", text, dayOf(notice.at).toString(), clockText(notice.at)),
                    title, dueText(notice.at), link = notice.link.takeIf { it.isNotBlank() }, notice = notice))
            }
            if (kind == "inbox") return@buildList
        }
        if (kind !in listOf("lessons", "exams", "schedule")) for (d in deadlines) {
            if (scope.isNotEmpty() && d.completionKey() !in scope) continue
            if (!plan.matchesCourse(d.course)) continue
            val state = ui.answerKind(d)
            val title = (if (d.hasGroupMarker()) "Bài nhóm · " else "") + "${d.title} · ${d.course}"
            val description = if (kind == "requirements" && !ui.sample && canSubmit(d.site, d.quiz))
                (attachedRequirements(d.site, d.id) + d.description).joinToString("\n") else d.description
            val detail = bothDue(d) + "  " + (if (state == "done") "Đã đánh dấu xong" else statusNote(d) ?: statusText(d.status))
            val record = if (state == "done" && d.site == PERSONAL) "personal_done" else state
            val fact = StudyFact(record, "$title\n${description.take(16000)}", dayOf(d.due).toString(), clockText(d.due))
            add(Answer(fact, title, detail, deadline = d))
        }
        if (scope.isNotEmpty()) return@buildList
        val days = if (kind in listOf("lessons", "free", "schedule", "search")) runCatching {
            val window = requireNotNull(chatLessonWindow(input, today.toString()))
            val selectedDay = pick?.fact?.takeIf { it.kind == "lesson" }?.date
            val first = LocalDate.parse(selectedDay ?: window.from)
            val count = if (selectedDay == null) window.days.toInt() else 1
            (0 until count step 62).flatMap { offset ->
                val date = first.plusDays(offset.toLong()).toString()
                val length = minOf(62, count - offset).toUInt()
                if (ui.sample) sampleLessons(date, length) else lessons(date, length)
            }
        }.getOrDefault(ui.lessonsAhead) else emptyList()
        for (day in days) for (l in day.lessons.filterNot { it.off }) {
            add(Answer(StudyFact("lesson", l.name + " · " + l.room, day.date, "${clockText(l.start)}-${clockText(l.end)}"), l.name,
                joinDetails("${dueText(l.start)} đến ${clockText(l.end)}", roomLine(l.room, ui.twoCampuses)), lessonCode = l.code))
        }
        if (kind in listOf("exams", "schedule", "free", "search")) for (e in examBook?.rows.orEmpty()) {
            val at = e.at ?: continue
            add(Answer(StudyFact("exam", "${e.name} · ${examDetails(e)}", dayOf(at).toString(), clockText(at)), e.name, listOf(dueText(at), examDetails(e, ui.twoCampuses)).filter(String::isNotBlank).joinToString(", "), examKey = e.key))
        }
    }
    val candidates = when {
        plan.course.isEmpty() -> facts
        kind == "exams" && pick == null -> facts.filter { it.examKey in plan.examKeys }
        else -> facts.filter { plan.matchesCourse(it.course, it.lessonCode) }
    }
    val studyFacts = candidates.map { it.fact }
    val indices = when {
        pick != null -> listOfNotNull(candidates.indices.singleOrNull { pick.sameSource(candidates[it]) }?.toUInt())
        plan.follow -> askFollowUp(input, now, studyFacts)
        else -> askLumus(input, now, studyFacts)
    }
    val matched = answerMatches(candidates, indices)
    if (pick != null && matched.isEmpty()) {
        return ChatTurn(question, "Mục vừa chọn đã thay đổi hoặc không còn trong dữ liệu. Bạn tra lại danh sách nhé.", emptyList())
    }
    // Do not merge requirements from different courses with the same Lab number.
    val rows = if (kind == "requirements" && !ambiguousLab(input, matched.size.toUInt())) matched.map { row ->
        row.copy(detail = checkRequirements(row.fact.text, emptyList()).joinToString("\n")
            .ifBlank { "Chưa xác định được yêu cầu. Mở bài để kiểm tra." })
    } else if (kind == "search") matched.map { row ->
        row.copy(detail = chatSourceLabel(row.fact.kind) + ", " + row.detail)
    } else if (kind == "schedule") matched.map { row ->
        row.copy(detail = (if (row.fact.kind == "lesson") "Học, " else "Thi, ") + row.detail)
    } else matched
    val first = rows.firstOrNull()
    val warning = if (newsWarning != null && rows.isEmpty()) newsWarning
        else if (kind == "exams" && rows.isEmpty() && ui.examsLoading) "Lịch thi đang cập nhật. Bạn thử lại sau một lát nhé."
        else reviewChatAnswer(kind, studyFacts.map { it.copy(text = it.text.substringBefore('\n')) }, indices,
            ui.sample || if (kind == "lessons" || kind == "schedule") ui.hasTimetable else ui.hasDeadlineSource, now)
    val note = warning ?: if (kind == "free") availabilitySummary(input, now, studyFacts)
        else first?.let { groundedReply(kind, input, rows.size.toUInt(), it.fact, now) }
            ?: chatReply(input, kind, rows.size.toUInt(), first?.course.orEmpty(), first?.fact?.date.orEmpty(),
            first?.fact?.time.orEmpty(), plan.follow || pick != null || plan.course.isNotEmpty())
    val course = plan.course.ifEmpty {
        first?.course?.takeIf { name -> name.isNotEmpty() && rows.all { it.course == name } &&
            explicitChatCourse(question, name) }.orEmpty()
    }
    val stale = ui.agenda?.synced?.takeIf { it > 0 && !ui.sample && rows.isNotEmpty() }?.let {
        chatFreshness(kind, (System.currentTimeMillis() / 1000 - it) / 60)
    }
    val reply = listOfNotNull(note, newsWarning?.takeIf { rows.isNotEmpty() }, stale).joinToString("\n")
    return ChatTurn(question, reply, rows, kind = kind, course = course,
        query = if (pick != null) prior?.query ?: input else input, linked = pick != null || plan.follow)
}

// Owned by the assistant screen. Navigating to a source or Scan keeps the
// conversation, while leaving the screen discards it with the back stack entry.
internal class ChatTurn(val question: String, val note: String, val rows: List<Answer>, val pending: String = "",
    val kind: String = "", val course: String = "", val query: String = question, val linked: Boolean = false) {
    var vote by mutableStateOf<Boolean?>(null)
    var voting by mutableStateOf(false)

    // A request to Lumus: what was said after it, its open card, then one quiet line.
    val said = mutableStateListOf<String>()
    var card by mutableStateOf<CommandCard?>(null)
    var line by mutableStateOf<String?>(null)
    // Set while this turn's save is the one "Hoàn tác" takes back.
    var saved by mutableStateOf<Int?>(null)
    val command get() = card != null || line != null
}

internal class LumusChat {
    var generation = 0L
        private set
    val turns = mutableStateListOf<ChatTurn>()
    var sending by mutableStateOf<String?>(null)
        private set

    // One card or core request at a time.
    var busy by mutableStateOf(false)
    val open: ChatTurn? get() = turns.lastOrNull { it.card != null }

    /** Adds a turn; [sentence] is the request it answers, if one is waiting. */
    fun add(turn: ChatTurn, sentence: String?): ChatTurn {
        if (sentence != null) {
            if (sentence != sending) return turn
            sending = null
        }
        if (turns.size >= 20) turns.removeAt(0)
        turns.add(turn)
        return turn
    }

    // The card turn moves below whatever was said last, and changes in place.
    private fun current(sentence: String?, change: (ChatTurn) -> Unit): ChatTurn {
        val turn = open ?: return add(ChatTurn(sentence.orEmpty(), "", emptyList()).also(change), sentence)
        if (sentence != null) {
            if (sentence != sending) return turn
            turn.said.add(sentence)
            sending = null
        }
        change(turn)
        if (turns.last() !== turn) {
            turns.remove(turn)
            turns.add(turn)
        }
        return turn
    }

    fun show(card: CommandCard, sentence: String?) {
        current(sentence) { it.card = card }
    }

    fun settle(line: String, sentence: String?) = current(sentence) {
        it.card = null
        it.line = line
    }

    fun previous(numbered: Boolean): ChatTurn? {
        val answered = turns.asReversed().asSequence().filter { it.pending.isEmpty() && !it.command }
        if (numbered) {
            val anchor = answered.firstOrNull { !it.linked || it.rows.size != 1 }
            if (anchor != null && anchor.rows.size > 1) return anchor
        }
        return answered.firstOrNull()
    }

    fun send(text: String): Boolean {
        if (sending != null || text.isBlank()) return false
        sending = text.trim()
        return true
    }

    fun reply(turn: ChatTurn) {
        if (turn.question != sending) return
        if (turns.size >= 20) turns.removeAt(0)
        turns.add(turn)
        sending = null
    }

    fun reset() {
        generation++
        busy = false
        sending = null
        turns.clear()
    }
}

internal fun voiceDraft(prefix: String, text: String) =
    (if (prefix.isBlank()) text else "${prefix.trimEnd()} $text")

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Conversation(screen: Screen.Assistant, ui: UiState, model: LumusModel, modifier: Modifier) {
    val chat = screen.chat
    var draft by screen.input
    val prefix = draft
    fun send(text: String) {
        if (chat.send(text)) draft = ""
    }
    val voice = if (screen.captureListening) VoiceInput(true, {}, {}) else rememberVoice(ui, ui.screen == screen, onDone = { send(voiceDraft(prefix, it)) }) { text ->
        draft = voiceDraft(prefix, text)
    }
    fun type(text: String) {
        voice?.cancel()
        send(text)
    }
    val question = chat.sending
    val card = chat.open?.card
    val state = rememberLazyListState()
    val palette = rememberPalette(ui)
    // The first question loads the models; do it while the person is still typing.
    LaunchedEffect(Unit) {
        withContext(Dispatchers.IO) { studyChatTurn("Mai học gì?", "", "", emptyList(), "", "", true, emptyList(), emptyMap(), emptyMap()) }
    }
    LaunchedEffect(chat, question, chat.busy) {
        if (question == null) return@LaunchedEffect
        val previous = chat.previous(reselectChat(question))
        val pending = chat.turns.lastOrNull { !it.command }?.pending.orEmpty()
        model.converse(chat, question, screen.about) {
            runCatching { answerRows(question, ui, LocalDate.now(), previous, pending) }
                .getOrElse { ChatTurn(question, "Chưa đọc được dữ liệu. Hãy thử lại.", emptyList()) }
        }
    }
    // The shortcut may only listen once this screen is in front.
    val owner = LocalLifecycleOwner.current
    val listen = screen.listen.value
    LaunchedEffect(listen, voice == null) {
        if (!listen || voice == null) return@LaunchedEffect
        owner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            screen.listen.value = false
            if (!voice.listening) voice.toggle()
        }
    }
    LaunchedEffect(chat.turns.lastOrNull(), question, card, chat.turns.lastOrNull()?.line) {
        if (question != null || chat.turns.isNotEmpty()) {
            state.animateScrollToItem(if (question != null) chat.turns.size else chat.turns.lastIndex.coerceAtLeast(0), Int.MAX_VALUE / 2)
        }
    }
    // The card grows as it changes and the keyboard shrinks the room; keep its buttons in sight.
    LaunchedEffect(state, chat) {
        snapshotFlow {
            val l = state.layoutInfo
            l.visibleItemsInfo.lastOrNull { it.index == l.totalItemsCount - 1 }?.let { l.viewportSize.height to it.size }
        }.filterNotNull().distinctUntilChanged().collect { if (chat.open != null) state.scrollBy(100_000f) }
    }
    BackHandler(enabled = card != null) { model.dismissCard(chat) }
    Column(modifier.page()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = Edge).rowBleed(TextPad), verticalAlignment = Alignment.CenterVertically) {
            LButton("Quét", { model.go(Screen.Assistant()) }, kind = Kind.Quiet, leading = icon("scan"))
            Spacer(Modifier.weight(1f))
            if (chat.turns.isNotEmpty() || question != null) {
                LButton("Chat mới", { voice?.cancel(); model.forgetChat(chat); draft = "" }, kind = Kind.Quiet)
            }
        }
        if (ui.incoming != null) LButton("Mở nội dung vừa chia sẻ", model::openIncoming, kind = Kind.Tint)
        FadingList(Modifier.weight(1f), state, contentPadding = PaddingValues(horizontal = Edge, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            if (chat.turns.isEmpty() && question == null) item {
                Text("Bạn cần gì?", style = MaterialTheme.typography.titleMedium)
                Spacer(Modifier.height(12.dp))
                // A short phone has room for the student's own requests and two questions, not all of it.
                val short = LocalConfiguration.current.screenHeightDp < 700
                if (!ui.sample && !short && screen.about == null) Muted("Khi đã chọn môn, nhắn “Gọi môn này là…” để đặt biệt danh.", small = true)
                val own = if (ui.sample) emptyList() else screen.about?.examples ?:
                    commandExamples(ui.lessonsAhead, allDeadlines(ui, now()), ui.completed, now())
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    val asks = listOf("Tuần này còn deadline nào?", "Mai học phòng nào?", "Tuần sau thi môn gì?", "Bài nào đang nháp?", "Có tin học bổng nào?", "Tìm mọi nơi học bổng")
                    for (example in own + asks.take(if (screen.about != null && !ui.sample) 0 else if (short) 2 else asks.size)) {
                        LButton(example, { type(example) }, kind = Kind.Tint)
                    }
                }
            }
            chat.turns.forEach { turn ->
                item { key(turn) {
                    if (turn.command) CommandTurn(turn, palette, chat, model)
                    else ChatMessage(turn.question, turn.note, turn.rows, model, turn, ui.sample,
                        revise = if (draft.isEmpty() && question == null) ({ voice?.cancel(); draft = turn.question }) else null)
                } }
            }
            if (question != null) item { ChatMessage(question, "Đang tìm…", emptyList(), model) }
        }
        ui.agenda?.synced?.takeIf { it > 0 && question == null &&
            chat.turns.lastOrNull()?.kind in listOf("open", "draft", "submitted", "group", "requirements",
                "status", "content", "countdown") }?.let {
            Muted("Courses, ${dueText(it)}", Modifier.padding(horizontal = Edge), small = true)
        }
        screen.about?.current(ui)?.let {
            Text("Đang mở: ${it.name}", Modifier.padding(horizontal = Edge), style = MaterialTheme.typography.bodyMedium,
                color = lumus.ink2, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        ChatBar(
            draft, { voice?.cancel(); draft = it },
            placeholder = when {
                voice?.listening == true -> "Đang nghe…"
                // With large type the example would take a second line and push the card up.
                card != null -> if (LocalDensity.current.fontScale > 1.15f) "Nói thêm…" else "Nói thêm, ví dụ “à 3 giờ cơ”"
                else -> "Nhắn cho Lumus…"
            },
            voice = voice,
            send = {
                if (draft.isNotBlank()) type(draft)
                else if (card?.ready == true && card.question.isEmpty()) model.agreeCard(chat)
            },
        )
    }
}

/** The field with a round button the thumb reaches: the microphone, or send once something is typed. */
@Composable
private fun ChatBar(draft: String, edit: (String) -> Unit, placeholder: String, voice: VoiceInput?, send: () -> Unit) {
    var typing by remember { mutableStateOf(false) }
    Row(Modifier.padding(horizontal = 20.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        BasicTextField(
            draft, edit, Modifier.weight(1f).onFocusChanged { typing = it.isFocused },
            singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(color = lumus.ink),
            cursorBrush = SolidColor(lumus.blue),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send, autoCorrectEnabled = false),
            keyboardActions = KeyboardActions(onSend = { send() }),
            decorationBox = { field ->
                Box(Modifier.background(lumus.soft, RoundedCornerShape(18.dp)).typeThread(typing).heightIn(min = 56.dp).padding(horizontal = 20.dp, vertical = 8.dp),
                    contentAlignment = Alignment.CenterStart) {
                    if (draft.isEmpty()) Text(placeholder, color = lumus.ink2, style = MaterialTheme.typography.bodyMedium, maxLines = 2)
                    field()
                }
            },
        )
        val listening = voice?.listening == true
        val typed = draft.isNotBlank() && !listening || voice == null
        val label = if (typed) "Gửi" else if (listening) "Dừng nghe" else "Nói với Lumus"
        Box(
            Modifier.size(56.dp).clip(RoundedCornerShape(18.dp)).background(lumus.blue)
                .clickable(role = Role.Button, onClickLabel = label) { if (typed) send() else voice?.toggle?.invoke() }
                .semantics { contentDescription = label },
            contentAlignment = Alignment.Center,
        ) {
            if (listening) Box(Modifier.size(16.dp).background(lumus.onBlue, RoundedCornerShape(4.dp)))
            else Icon(icon(if (typed) "send" else "mic"), null, Modifier.size(25.dp), tint = lumus.onBlue)
        }
    }
}

@Composable
private fun Bubble(text: String) {
    val colors = MaterialTheme.colorScheme
    Box(Modifier.fillMaxWidth().padding(start = 28.dp), contentAlignment = Alignment.CenterEnd) {
        Text(text, Modifier.background(colors.primaryContainer, MaterialTheme.shapes.large).padding(horizontal = 14.dp, vertical = 10.dp),
            color = colors.onPrimaryContainer, style = MaterialTheme.typography.bodyLarge)
    }
}

@Composable
private fun CommandTurn(turn: ChatTurn, palette: Map<String, Int>, chat: LumusChat, model: LumusModel) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (turn.question.isNotEmpty()) Bubble(turn.question)
        for (more in turn.said) Bubble(more)
        turn.card?.let { CommandCardView(it, palette, chat, model) }
        if (turn.card == null) turn.line?.let { line ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(line, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium)
                if (turn.saved == model.edits) LButton("Hoàn tác", { model.undoEdit(turn) }, kind = Kind.Quiet)
            }
        }
    }
}

@Composable
private fun ChatMessage(question: String, note: String, rows: List<Answer>, model: LumusModel,
    turn: ChatTurn? = null, sample: Boolean = false, revise: (() -> Unit)? = null) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var expanded by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Bubble(question)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(note, style = MaterialTheme.typography.bodyMedium)
            if (rows.isNotEmpty()) GroupOf((if (expanded) rows else rows.take(3)).withIndex().toList()) { (i, row) ->
                val label = if (rows.size > 1) "${i + 1}. ${row.label}" else row.label
                GroupRow(label, row.detail, onClick = {
                    when {
                        row.deadline != null -> openDeadline(model, row.deadline)
                        row.notice != null -> model.readNotice(row.notice)
                        row.link != null -> openLink(context, row.link)
                        row.fact.kind == "exam" -> model.showExams()
                        else -> {
                            model.go(Screen.Week)
                            model.showCalendar(LocalDate.parse(row.fact.date))
                        }
                    }
                }, chevron = true)
            }
            if (rows.size > 3) LButton(if (expanded) "Thu gọn" else "Xem tất cả",
                { expanded = !expanded }, Modifier.rowBleed(TextPad), kind = Kind.Quiet)
            if (turn != null && turn.pending.isEmpty()) {
                fun rate(correct: Boolean) {
                    if (turn.voting || turn.vote != null) return
                    turn.voting = true
                    scope.launch {
                        try {
                            if (sample || withContext(Dispatchers.IO) { rateChatKind(turn.kind, correct) }) turn.vote = correct
                            else model.notify("Chưa lưu được phản hồi.")
                        } finally {
                            turn.voting = false
                        }
                    }
                }
                when (turn.vote) {
                    true -> Muted("Cảm ơn bạn!", small = true)
                    false -> {
                        val content = (listOf(question, note) + rows.map { "${it.label} ${it.detail}" }).joinToString("\n")
                        InlineReport(Correction(AiPlace.CHAT, content, content, turn.kind), opened = true)
                        if (revise != null) LButton("Sửa câu hỏi", revise, Modifier.rowBleed(TextPad), kind = Kind.Quiet)
                        Muted("Bạn có thể sửa bằng cách nhắn “Ý mình là…”", small = true)
                    }
                    null -> Row(Modifier.rowBleed(TextPad)) {
                        LButton("Đúng", { rate(true) }, enabled = !turn.voting, kind = Kind.Quiet)
                        LButton("Chưa đúng", { rate(false) }, enabled = !turn.voting, kind = Kind.Quiet)
                    }
                }
            }
        }
    }
}
