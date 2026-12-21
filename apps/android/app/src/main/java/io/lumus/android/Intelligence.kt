package io.lumus.android

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.ui.Alignment
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.lumus_core.*
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.ResolverStyle

private val dayFormat = DateTimeFormatter.ofPattern("dd/MM/uuuu").withResolverStyle(ResolverStyle.STRICT)

internal fun referenceDay(value: String): String? = if (value.isBlank()) ""
    else runCatching { LocalDate.parse(value.trim(), dayFormat).toString() }.getOrNull()

internal fun displayDate(value: String) =
    runCatching { LocalDate.parse(value).format(dayFormat) }.getOrDefault("")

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
internal fun EdgeAiSetting(app: LumusApp) {
    val enabled = app.edgeAiEnabled
    var ready by remember(enabled) { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(enabled) {
        if (enabled) ready = withContext(Dispatchers.Default) { edgeAiReady() }
    }
    GroupRow(
        "Edge AI trên thiết bị", edgeAiStatus(enabled, ready),
        leading = { Icon(icon("layers"), null) },
        onClick = { app.selectEdgeAi(!enabled) }, switchState = enabled,
    ) {
        Switch(checked = enabled, onCheckedChange = null)
    }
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
                    if (extra.any { line.contains(it) }) "Từ Quét • $line" else line
                }
            }.getOrDefault(emptyList())
        }
    }
    if (rows.isNotEmpty()) Group {
        Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Kiểm tra bài nộp", style = MaterialTheme.typography.titleMedium)
            rows.forEach { Text(it, style = MaterialTheme.typography.bodyMedium) }
            Muted("Hãy đối chiếu với yêu cầu gốc trước khi nộp.", small = true)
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
    "Bài diễn đàn đã chỉnh sửa" -> null // Discovery time is not the original posting time.
    else -> dayOf(at)
}

private fun findSuggestions(ui: UiState): List<Suggestion> {
    val now = java.time.LocalDateTime.now()
    val today = now.toLocalDate().toString()
    val clock = now.format(DateTimeFormatter.ofPattern("HH:mm"))
    val fromInbox = ui.inbox.items.asSequence()
        .filter { "diễn đàn" in it.kind || it.kind == "Tin trường" }
        .distinctBy { it.link.ifBlank { noticeKey(it) } }.take(15)
        .flatMap { n ->
            val day = n.analysisDate()
            analyzeText((n.body + "\n" + n.content).take(16000), day?.toString().orEmpty())
                .map { Suggestion(it, notice = n) }
        }
    val fromItems = ui.agenda?.items.orEmpty().asSequence()
        .filter { !it.quiz && it.status != DeadlineStatus.SUBMITTED && it.completionKey() !in ui.completed }
        .take(15).flatMap { d ->
            analyzeText(d.description.take(16000), "").filter { row ->
                row.date.isNotEmpty() && (row.date != dayOf(d.due).toString() ||
                    row.time.isNotEmpty() && row.time != clockText(d.due))
            }.map { Suggestion(it, assignment = d) }
        }
    return (fromInbox + fromItems).filter { s ->
        val row = s.row
        row.kind == "task" && (row.date > today ||
            (row.date == today && (row.time.isEmpty() || row.time > clock))) &&
            ui.personal.none { it.note == row.quote && it.course == s.assignment?.course.orEmpty() }
    }.distinctBy { listOf(it.row.quote, it.row.title, it.row.date, it.row.time, it.assignment?.site, it.assignment?.id, it.notice?.link) }
        .filter { ui.sample || !insightDismissed(it.key()) }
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
        if (hints.isNotEmpty()) {
            if (hints.size > 1) {
                SectionHeader("Việc có thể bạn bỏ sót", if (expanded) "Thu gọn" else "Xem tất cả") {
                    expanded = !expanded
                }
            } else SectionHeader("Việc có thể bạn bỏ sót")
            Group {
                for (s in hints.take(if (expanded) hints.size else 1)) {
                    val row = s.row
                    GroupRow(row.title, listOf(displayDate(row.date), row.time, s.assignment?.course.orEmpty())
                        .filter { it.isNotBlank() }.joinToString(" "), onClick = {
                        model.go(Screen.Task(row.taskDraft(s.assignment?.course.orEmpty())))
                    }, chevron = true)
                    s.assignment?.let { Muted("Hạn trên Courses: ${dueText(it.due)}", Modifier.padding(horizontal = Gutter)) }
                    Row(Modifier.padding(horizontal = 8.dp)) {
                        LButton("Xem nguồn", {
                            s.notice?.let { model.go(Screen.Reader(it)) }
                            s.assignment?.let { openDeadline(model, it) }
                        }, kind = Kind.Quiet)
                        LButton("Bỏ qua", {
                            scope.launch {
                                if (ui.sample || withContext(Dispatchers.IO) { dismissInsight(s.key()) }) hints = hints - s
                                else model.notify("Chưa lưu được lựa chọn.")
                            }
                        }, kind = Kind.Quiet)
                    }
                }
            }
        }
    }
}

@Composable
internal fun IntelligenceScreen(screen: Screen.Assistant, ui: UiState, model: LumusModel, modifier: Modifier) {
    var text by screen.input
    var posted by screen.posted
    var course by screen.course
    var requested by screen.analyze
    FadingColumn(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (ui.incoming != null) LButton("Mở nội dung vừa chia sẻ", model::openIncoming, kind = Kind.Tint)
        if (screen.ask) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Box(Modifier.weight(1f)) {
                    SearchField(text, { text = it.take(300) }, "Nhập câu hỏi", autoFocus = true)
                }
                LButton("Quét", { model.go(Screen.Assistant()) }, kind = Kind.Quiet, leading = icon("scan"))
            }
            if (text.isBlank()) {
                Muted("Tìm trong dữ liệu đã lưu trên máy.", small = true)
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (example in listOf("Mai học phòng nào?", "Tuần sau thi môn gì?", "Bài nào đang nháp?", "Có tin học bổng nào?")) {
                        LButton(example, { text = example }, kind = Kind.Tint)
                    }
                }
            } else AskResults(text, ui, model)
        } else {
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
                LumusTextField(
                    posted,
                    { requested = false; posted = it.take(10) },
                    Modifier.fillMaxWidth(),
                    singleLine = true,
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
                        if (empty) LButton("Thêm việc", model::newTask, kind = Kind.Quiet)
                    }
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
            Group {
                Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(when (row.kind) {
                        "off" -> "Nghỉ học"
                        "makeup" -> "Học bù"
                        "online" -> "Học trực tuyến"
                        "room" -> "Đổi phòng"
                        else -> "Việc cần làm"
                    }, style = MaterialTheme.typography.titleMedium)
                    Text(row.quote)
                    Muted(listOf(displayDate(row.date).ifEmpty { "Chưa rõ ngày" }, row.time.ifBlank { "Chưa rõ giờ" }).joinToString(" "))
                    if (row.kind != "task") {
                        ScheduleSuggestion(row, course, date, model, ui.sample)
                    }
                    if (saved) Muted("Đã lưu việc")
                    else LButton("Xem và thêm việc", { model.go(Screen.Task(row.taskDraft(course))) }, kind = Kind.Tint)
                }
            }
        }
        for (row in results.filter { it.kind == "requirement" }) {
            RequirementLink(row, ui, model)
        }
        LButton("Sửa nội dung quét", { model.goBack() }, kind = Kind.Quiet)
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
    Group {
        Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Yêu cầu nộp bài", style = MaterialTheme.typography.titleMedium)
            Text(row.quote)
            if (linked != null) Muted("Đã gắn vào ${linked?.title}")
            else if (!ui.sample) {
                val choices = ui.agenda?.items.orEmpty().filterNot { it.quiz || it.status == DeadlineStatus.SUBMITTED }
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
}

private data class Answer(val fact: StudyFact, val label: String, val detail: String,
    val deadline: Deadline? = null, val link: String? = null)

// allDeadlines marks completed rows as submitted for display. Only Courses confirms a submission.
internal fun UiState.answerKind(d: Deadline): String = when {
    d.site == PERSONAL -> if (d.status == DeadlineStatus.SUBMITTED) "done" else "personal"
    canUndoMark(d) -> "done"
    d.status == DeadlineStatus.PENDING -> "unknown"
    else -> d.status.name.lowercase()
}

private val groupMarker = Regex("""\b(cac nhom|moi nhom|bai nhom|dai dien nhom|nhom truong)\b""")

internal fun Deadline.hasGroupMarker() = team || (site == PERSONAL &&
    groupMarker.containsMatchIn(searchKey("$title $description")))

internal fun <T> answerMatches(source: List<T>, indices: List<UInt>): List<T> =
    indices.mapNotNull { source.getOrNull(it.toInt()) }

private fun answerRows(input: String, ui: UiState, today: LocalDate): Pair<String, List<Answer>> {
    val kind = queryKind(input)
    if (kind == "unsupported") return "Hãy hỏi từng việc, ví dụ “Mai học phòng nào?” hoặc “Bài nào đang nháp?”." to emptyList()
    val facts = buildList {
        for (d in allDeadlines(ui, System.currentTimeMillis() / 1000)) {
            val state = ui.answerKind(d)
            val title = listOf(d.title, d.course, if (d.hasGroupMarker()) "bài nhóm" else "").filter { it.isNotBlank() }.joinToString(" ")
            val detail = if (kind == "requirements") checkRequirements(
                ((if (ui.sample || d.site == PERSONAL) emptyList() else attachedRequirements(d.site, d.id)) + d.description).joinToString("\n"), emptyList()).joinToString("\n")
                .ifBlank { d.description.take(350) } else dueText(d.due) + "  " + (if (state == "done") "Đã đánh dấu xong" else statusNote(d) ?: statusText(d.status))
            add(Answer(StudyFact(state, title, dayOf(d.due).toString(), clockText(d.due)), title, detail, deadline = d))
        }
        // Match desktop's inclusive 0..35 day window without loading the timetable for unrelated questions.
        val days = if (kind == "lessons" || kind == "free") runCatching {
            if (ui.sample) sampleLessons(today.toString(), 36u) else lessons(today.toString(), 36u)
        }.getOrDefault(ui.lessonsAhead) else emptyList()
        for (day in days) for (l in day.lessons.filterNot { it.off }) {
            add(Answer(StudyFact("lesson", l.name + " " + l.room, day.date, "${clockText(l.start)}-${clockText(l.end)}"), l.name,
                "${dueText(l.start)} – ${clockText(l.end)}  ${l.room}"))
        }
        for (e in ui.exams?.rows.orEmpty()) {
            val at = e.at ?: continue
            add(Answer(StudyFact("exam", e.name, dayOf(at).toString(), clockText(at)), e.name, dueText(at) + "  " + examDetails(e)))
        }
        for (p in ui.news?.posts.orEmpty().filter { it.hidden == null }) {
            add(Answer(StudyFact("news", p.title, dayOf(p.day).toString(), ""), p.title, displayDate(dayOf(p.day).toString()), link = p.link))
        }
    }
    val studyFacts = facts.map { it.fact }
    val rows = answerMatches(facts, askLumus(input, today.toString(), studyFacts))
    return when {
        kind == "free" -> availabilitySummary(input, today.toString(), studyFacts.filter { it.kind == "lesson" || it.kind == "exam" })
        rows.isEmpty() -> "Chưa có dữ liệu phù hợp trên máy."
        else -> "Tìm thấy ${rows.size} kết quả"
    } to rows
}

@Composable
private fun AskResults(text: String, ui: UiState, model: LumusModel) {
    val context = LocalContext.current
    val today = LocalDate.now()
    key(text, today, ui.sample, ui.studies, ui.sites, ui.portal, ui.agenda, ui.exams, ui.news,
        ui.personal, ui.completed, ui.lessonsAhead, edgeAiEnabled()) {
        var response by remember { mutableStateOf<Pair<String, List<Answer>>?>(null) }
        LaunchedEffect(Unit) {
            delay(320)
            response = withContext(Dispatchers.Default) {
                runCatching { answerRows(text, ui, today) }.getOrElse { "Chưa đọc được dữ liệu." to emptyList() }
            }
        }
        Muted(response?.first ?: "Đang tìm…")
        ui.agenda?.synced?.takeIf { it > 0 }?.let { Muted("Đồng bộ Courses lúc ${dueText(it)}", small = true) }
        val results = response?.second.orEmpty()
        var count by remember { mutableIntStateOf(10) }
        if (results.isNotEmpty()) GroupOf(results.take(count)) { row ->
            GroupRow(row.label, row.detail, onClick = {
                when {
                    row.deadline != null -> openDeadline(model, row.deadline)
                    row.link != null -> openLink(context, row.link)
                    row.fact.kind == "exam" -> model.showTab(Tab.EXAMS)
                    else -> {
                        model.go(Screen.Week)
                        model.showCalendar(LocalDate.parse(row.fact.date))
                    }
                }
            }, chevron = true)
        }
        if (count < results.size) LButton("Xem thêm", { count += 10 }, kind = Kind.Quiet)
    }
}
