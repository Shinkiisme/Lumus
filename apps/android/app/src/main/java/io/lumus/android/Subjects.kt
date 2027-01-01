package io.lumus.android

import androidx.compose.foundation.layout.height
import android.content.Context
import android.content.Intent
import android.webkit.MimeTypeMap
import android.widget.Toast
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import uniffi.lumus_core.DeadlineStatus
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import java.io.File
import uniffi.lumus_core.DocInfo
import uniffi.lumus_core.ExamBook
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.SubjectInfo

internal fun subjectsEmptyText(sites: List<SiteInfo>, hasQuery: Boolean): String = when {
    hasQuery -> "Không tìm thấy kết quả."
    sites.isNotEmpty() && sites.none { it.enabled } -> "Đã tắt đồng bộ Courses. Bật lại trong Cài đặt để xem môn học."
    sites.none { it.enabled && it.signedIn } -> "Đăng nhập Courses để xem môn học."
    else -> "Không có môn nào trong kỳ này."
}

/** How far a course is. Without lessons it still waits for its exam and its last work. */
internal enum class Stage { LEARNING, EXAM, WAITING, OVER }

internal fun stageOf(s: SubjectInfo, current: String, exams: ExamBook?, work: Boolean, now: Long): Stage {
    if (!s.ended) return Stage.LEARNING
    val rows = exams?.rows.orEmpty().filter { subjectKey(it.name) == subjectKey(s.name) }
    return when {
        rows.any { (it.at ?: 0) > now } -> Stage.EXAM
        s.closed || s.term != current -> Stage.OVER
        // An exam list never read says nothing about the exam.
        work || exams == null || exams.refreshed <= 0 || rows.any(::undated) -> Stage.WAITING
        else -> Stage.OVER
    }
}

internal fun undated(e: ExamRow) = e.at == null && !e.mid

internal fun subjectCardSubtitle(s: SubjectInfo, stage: Stage = Stage.LEARNING): String = listOfNotNull(
    s.listCode.takeIf { it.isNotBlank() },
    s.site.takeIf { it.isNotBlank() },
    when (stage) { Stage.LEARNING -> null; Stage.OVER -> "Đã kết thúc"; else -> "Đã nghỉ học" },
    if (s.saved > 0u) "${s.saved} tệp đã tải" else null,
    if (s.classroomWork > 0u) "${s.classroomWork} bài" else null,
).joinToString(", ")

// The soonest exam of each subject; one may still have both its midterm and its final.
internal fun nextExams(rows: List<ExamRow>, now: Long): Map<String, Long> =
    rows.filter { (it.at ?: 0) > now }.groupBy { subjectKey(it.name) }.mapValues { (_, list) -> list.minOf { it.at!! } }

internal fun cardTag(exam: Boolean, work: Int?, newItems: UInt, resting: Boolean = false): String = listOfNotNull(
    "Đã nghỉ học".takeIf { resting },
    if (exam) "Thi".takeUnless { resting } else work?.let { "$it bài" },
    newItems.takeIf { it > 0u }?.let { "$it mục mới" },
).joinToString(", ")

internal fun docRowSubtitle(d: DocInfo, busy: Boolean): String = listOfNotNull(
    d.mark.takeIf { it.isNotBlank() },
    d.size.takeIf { it.isNotBlank() },
    d.source.takeIf { it.isNotBlank() },
    when {
        busy -> "Đang tải…"
        d.path != null -> "Đã tải"
        else -> null
    },
).joinToString(", ")

internal fun subjectMatchesQuery(s: SubjectInfo, query: String): Boolean =
    query.isEmpty() || query in searchKey("${s.name} ${s.short} ${s.listCode} ${s.site} ${s.searchText}")

/** Opens a downloaded document in whichever app handles its type. */
fun openFile(context: Context, path: String, onError: ((String) -> Unit)? = null) {
    val file = File(path)
    val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()) ?: "*/*"
    try {
        val uri = FileProvider.getUriForFile(context, context.packageName + ".files", file)
        context.startActivity(
            Intent(Intent.ACTION_VIEW).setDataAndType(uri, type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),
        )
    } catch (_: Exception) {
        val msg = "Máy chưa có ứng dụng mở được tệp này."
        if (onError != null) onError(msg) else Toast.makeText(context, msg, Toast.LENGTH_LONG).show()
    }
}

internal fun academicYear(term: String): String {
    val start = term.substringBefore('-').toIntOrNull() ?: return ""
    return "${2000 + start}–${2001 + start}"
}

private fun semester(term: String) = when (val number = term.substringAfter('/')) {
    "" -> "Chưa rõ kỳ"
    "3" -> "Học kỳ hè"
    else -> "Học kỳ $number"
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TermPicker(term: String, current: String, counts: Map<String, Int>, shownCount: Int, onPick: (String?) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val colors = MaterialTheme.colorScheme
    val canChoose = counts.size > 1
    Row(
        Modifier.fillMaxWidth().rowGround()
            .then(if (canChoose) Modifier.clickable(role = Role.Button) { open = true } else Modifier)
            .heightIn(min = 48.dp).padding(horizontal = RowPad),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
            Text(
                if (term.isEmpty()) semester(term) else "${semester(term)}, ${academicYear(term)}",
                Modifier.weight(1f, fill = false), style = MaterialTheme.typography.titleMedium,
                color = if (canChoose) colors.primary else colors.onSurface,
            )
            if (canChoose) {
                val reduced = LocalReducedMotion.current
                val rotation by animateFloatAsState(
                    targetValue = if (open) 180f else 0f,
                    animationSpec = tween(motionDuration(Motion.MediumMs, reduced)),
                    label = "termChevron",
                )
                Icon(icon("down"), "Chọn học kỳ", Modifier.padding(start = 6.dp).size(18.dp).rotate(rotation), tint = colors.primary)
            }
        }
        Muted("$shownCount môn", Modifier.padding(start = 8.dp))
    }
    if (!open) return
    ChoiceSheet("Chọn học kỳ", { open = false }) {
        for ((year, terms) in counts.keys.sortedDescending().groupBy(::academicYear)) {
            item("year-$year") { DayHeader(year.ifEmpty { "Khác" }, "") }
            items(terms, key = { it }) { option ->
                ChoiceRow(
                    semester(option), option == term,
                    note = "Kỳ hiện tại".takeIf { option == current },
                    count = "${counts.getValue(option)} môn",
                ) {
                    open = false
                    onPick(option.takeUnless { it == current })
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SubjectsTab(ui: UiState, modifier: Modifier, model: LumusModel, header: @Composable () -> Unit) {
    val context = LocalContext.current
    val list = ui.subjects
    val current = list?.current.orEmpty()
    val faculty = ui.faculties.firstOrNull { it.key == ui.studies?.faculty }
    var askMajor by rememberSaveable { mutableStateOf(false) }
    fun programme() {
        model.schoolDocument(true) {
            if (it.startsWith("https://")) openLink(context, it)
            else openFile(context, it, model::notify)
        }
    }
    if (askMajor) ChoiceSheet("Bạn học ngành nào?", { askMajor = false }) {
        items(majorsToAsk(faculty, ui.studies?.major), key = { it.name }) { major ->
            ChoiceRow(major.name, false) {
                askMajor = false
                val program = ui.studies?.program?.takeIf { p -> major.programs.any { it.key == p } }
                    ?: major.preferredProgram ?: major.programs.singleOrNull()?.key
                model.saveChoice(faculty!!.key, major.name, program).invokeOnCompletion { programme() }
            }
        }
    }
    val counts = remember(list, ui.classroom) {
        list?.subjects.orEmpty().groupingBy { it.term }.eachCount().toMutableMap().apply {
            if (current.isNotEmpty() && isNotEmpty()) putIfAbsent(current, 0)
        }
    }
    val term = ui.subjectTerm?.takeIf { it in counts } ?: current
    val query = searchKey(ui.query.orEmpty())
    val shown = remember(list, term, query) {
        list?.subjects.orEmpty().filter {
            it.term == term && subjectMatchesQuery(it, query)
        }
    }
    val now = now()
    val today = dayOf(now)
    val next = ui.lessonsAhead.flatMap { it.lessons }.filter { !it.off && it.end > now }
        .groupBy { subjectKey(it.name) }.mapValues { (_, lessons) -> lessons.minOf { it.start } }
    val exams = nextExams(ui.exams?.rows.orEmpty(), now)
    val work = allDeadlines(ui, now).filter { it.status != DeadlineStatus.SUBMITTED }
        .groupingBy { subjectKey(it.course) }.eachCount()
    val columns = if (LocalDensity.current.fontScale > 1.4f) 1 else 2
    Refreshable(isRefreshing = ui.subjectsLoading || ui.classroomBusy, onRefresh = {
        model.loadSubjects(true)
        model.refreshClassroom()
    }, modifier = modifier) {
        FadingList(Modifier.fillMaxSize().page(), contentPadding = PaddingValues(bottom = AskRoom)) {
            // Keep the first key stable while the cached catalog is loading.
            item(key = "terms") {
                header()
                if (counts.size > 1) {
                    TermPicker(term, current, counts, shown.size, model::chooseTerm)

                }
            }
            if (list == null && ui.subjectsLoading) {
                item(key = "loading") {
                    Column(Modifier.padding(horizontal = Edge).padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Strokes(Modifier.fillMaxWidth())
                        Note("Đang tải danh sách môn…")
                    }
                }
            }
            items(list?.errors.orEmpty(), key = { "err-$it" }) {
                Text(it, Modifier.padding(horizontal = Edge, vertical = 4.dp), color = MaterialTheme.colorScheme.error)
            }
            if (list == null && !ui.subjectsLoading) {
                item(key = "none") {
                    Column(Modifier.padding(horizontal = Edge, vertical = 16.dp)) {
                        Text("Chưa có dữ liệu môn học.", style = MaterialTheme.typography.bodyLarge)
                        SignInLines(ui, model) { null }
                    }
                }
            }
            if (list != null && shown.isEmpty() && !ui.subjectsLoading) {
                item(key = "empty") {
                    Empty(
                        if (ui.classroom.email.isNotEmpty() && query.isBlank() && list.subjects.isEmpty())
                            "Chưa theo dõi lớp nào. Chọn lớp trong Cài đặt → Google và Portal."
                        else subjectsEmptyText(ui.sites, query.isNotEmpty()),
                    )
                    if (query.isBlank()) Column(Modifier.padding(horizontal = Edge)) { SignInLines(ui, model) { null } }
                }
            }
            if (shown.isNotEmpty()) item(key = "subjects") {
                val reduced = LocalReducedMotion.current
                // This term's colours are the app's; an earlier term is numbered on its own.
                val appColors = rememberPalette(ui)
                val palette = if (term == current) appColors
                else remember(shown) { subjectPalette(shown.map { it.name }) }
                AnimatedContent(
                    targetState = term to shown,
                    contentKey = { it.first },
                    transitionSpec = {
                        fadeIn(tween(fadeDuration(Motion.MediumMs, reduced))) togetherWith
                            fadeOut(tween(fadeDuration(120, reduced)))
                    },
                    label = "subjectsTerm",
                ) { (_, subjectsInTerm) ->
                    val ordered = if (term == current) subjectsInTerm.sortedBy {
                        val key = subjectKey(it.name)
                        minOf(next[key] ?: Long.MAX_VALUE, exams[key] ?: Long.MAX_VALUE)
                    } else subjectsInTerm
                    Column(Modifier.padding(horizontal = Edge, vertical = 18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        for (row in ordered.chunked(columns)) Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                            for (s in row) {
                                val key = subjectKey(s.name)
                                val stage = stageOf(s, current, ui.exams, key in work, now)
                                val resting = stage == Stage.EXAM || stage == Stage.WAITING
                                val at = if (term == current) listOfNotNull(next[key].takeIf { !s.ended }, exams[key]).minOrNull() else null
                                val detail = when {
                                    at == null -> when {
                                        stage == Stage.OVER -> "Đã kết thúc"
                                        resting && ui.exams?.rows.orEmpty().any { undated(it) && subjectKey(it.name) == key } -> "Chưa có giờ thi"
                                        else -> subjectCardSubtitle(s)
                                    }
                                    else -> {
                                        val date = dayOf(at)
                                        val whenText = when {
                                            date == today -> "Hôm nay"
                                            date == today.plusDays(1) -> "Ngày mai"
                                            date < today.plusDays(7) -> weekday(date)
                                            else -> "${date.dayOfMonth} tháng ${date.monthValue}"
                                        }
                                        (if (resting) "Thi ${whenText.replaceFirstChar(Char::lowercase)}" else whenText) + ", ${clockText(at)}"
                                    }
                                }
                                CourseBlock(subjectIndex(palette, s.name), if (stage == Stage.OVER) BlockKind.Finished else BlockKind.Normal,
                                    20.dp, Hatch(.6f, .6f), Modifier.weight(1f), { model.openSubject(s) }) {
                                    Column(Modifier.fillMaxWidth().heightIn(min = 138.dp).padding(start = 17.dp, end = 12.dp, top = 15.dp, bottom = 14.dp),
                                        verticalArrangement = Arrangement.SpaceBetween) {
                                        Text(wide(shortCourseName(s.name), -.026f), style = lumusStyle(18.5f, 1.26f, -.026f, FontWeight.SemiBold),
                                            maxLines = 2, overflow = TextOverflow.Ellipsis)
                                        Column(Modifier.padding(top = 6.dp)) {
                                            val tag = cardTag(at != null && at == exams[key], work[key].takeIf { term == current && stage != Stage.OVER },
                                                if (stage == Stage.OVER) 0u else s.newItems, resting)
                                            if (tag.isNotEmpty()) Text(tag, style = lumusStyle(14.5f, 1.42f, -.01f, FontWeight.SemiBold))
                                            Text(detail, style = lumusStyle(14.5f, 1.42f, -.01f), maxLines = 2, overflow = TextOverflow.Ellipsis)
                                        }
                                    }
                                }
                            }
                            if (row.size < columns) Spacer(Modifier.weight(1f))
                        }
                    }
                }
            }
            item(key = "programme") {
                if (counts.size == 1) TermPicker(term, current, counts, shown.size, model::chooseTerm)
                Box(Modifier.flatInset()) { GroupRow(
                    "Chương trình đào tạo",
                    "Đang mở…".takeIf { ui.pdfLoading },
                    onClick = { if (!ui.sample && majorsToAsk(faculty, ui.studies?.major).isNotEmpty()) askMajor = true else programme() },
                    chevron = true,
                ) }
            }
        }
    }
}

private enum class SubjectSheet { MERGE, SPLIT }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SubjectScreen(info: SubjectInfo, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val current = ui.subjects?.subjects?.find { it.id == info.id } ?: info
    val now = now()
    val stage = stageOf(current, ui.subjects?.current.orEmpty(), ui.exams,
        allDeadlines(ui, now).any { it.status != DeadlineStatus.SUBMITTED && subjectKey(it.course) == subjectKey(current.name) }, now)
    var confirm by remember(info.id) { mutableStateOf(false) }
    var removeDoc by remember(info.id) { mutableStateOf<DocInfo?>(null) }
    var sheet by remember(info.id) { mutableStateOf<SubjectSheet?>(null) }
    if (confirm) AskFirst(
        "Không còn buổi học?",
        "Ẩn các buổi học và học bù từ hôm nay nếu khớp mã môn và học kỳ. Lịch thi, hạn nộp và tài liệu vẫn được giữ.",
        "Đồng ý", { confirm = false }, danger = false,
    ) { model.setEnded(current) }
    removeDoc?.let { doc ->
        AskFirst("Xoá tệp trên máy?", "Xoá tệp ${doc.name} khỏi máy này? Bạn có thể tải lại trên Courses.", "Xoá", { removeDoc = null }) {
            model.removeDoc(doc.index)
        }
    }
    val detail = ui.subject?.takeIf { it.id == info.id }
    val candidates = remember(ui.subjects, current.term, current.id, ui.sample) {
        if (ui.sample) emptyList()
        else ui.subjects?.subjects.orEmpty().filter { it.term == current.term && it.id != current.id }
    }
    val documents = remember(detail) { detail?.docs.orEmpty().groupBy { it.section } }

    // Single sheet host: switches between merge picker and split picker without nesting sheets.
    sheet?.let { mode ->
        when (mode) {
            SubjectSheet.MERGE -> ChoiceSheet("Gộp với môn khác", { sheet = null }) {
                if (candidates.isEmpty()) item { GroupRow("Không có môn cùng kỳ để gộp.") }
                items(candidates, key = { it.id }) { target ->
                    GroupRow(
                        target.name,
                        subjectCardSubtitle(target),
                        onClick = {
                            sheet = null
                            model.mergeSubject(current.id, target.id)
                        },
                        chevron = true,
                    )
                }
            }
            SubjectSheet.SPLIT -> {
                val sources = detail?.sources.orEmpty()
                ChoiceSheet("Tách nguồn khỏi môn", { sheet = null }) {
                    items(sources, key = { it.key }) { src ->
                        GroupRow(
                            src.detail.ifBlank { src.label },
                            if (src.classroom) "Google Classroom" else "Courses HCMUS",
                            onClick = {
                                sheet = null
                                model.splitSubject(current.id, src.key)
                            },
                            titleColor = MaterialTheme.colorScheme.error,
                        )
                    }
                }
            }
        }
    }

    FadingList(modifier.page(), contentPadding = PaddingValues(bottom = 32.dp)) {
        item(key = "head") {
            CourseBlock(subjectIndex(rememberPalette(ui), current.name), if (stage == Stage.OVER) BlockKind.Finished else BlockKind.Normal,
                20.dp, Hatch(.6f, .6f), Modifier.padding(horizontal = Edge, vertical = 8.dp).fillMaxWidth()) {
                Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(current.name, style = MaterialTheme.typography.headlineSmall)
                    Text(subjectCardSubtitle(current, stage), style = MaterialTheme.typography.bodyMedium)
                }
            }
        }
        if (detail == null) {
            item(key = "loading") {
                Column(Modifier.padding(horizontal = Edge, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (ui.subjectLoading) {
                        Strokes(Modifier.fillMaxWidth())
                        Muted("Đang tải tài liệu…")
                    } else {
                        Muted("Không tải được môn học.")
                    }
                }
            }
            return@FadingList
        }
        items(detail.errors, key = { "e-$it" }) {
            Text(it, Modifier.padding(horizontal = Edge, vertical = 4.dp), color = MaterialTheme.colorScheme.error)
        }
        if (detail.classroomWork.isNotEmpty() || detail.sources.any { it.classroom }) {
            item(key = "cw-h") { SubjectSection("Bài tập Classroom") }
            if (detail.classroomWork.isEmpty()) {
                item(key = "cw-empty") { Muted("Chưa có bài tập trên Classroom.", Modifier.padding(horizontal = Edge)) }
            } else {
                item(key = "classroom-work") {
                    Flat(detail.classroomWork) { w ->
                        val hasLink = w.link.isNotEmpty()
                        val meta = listOfNotNull(
                            w.status,
                            w.due?.let { dueText(it) } ?: "Không có hạn",
                            w.source.takeIf { it.isNotBlank() },
                        ).joinToString(", ")
                        GroupRow(
                            w.title,
                            meta,
                            onClick = if (hasLink) ({ openLink(context, w.link) }) else null,
                            chevron = hasLink,
                        )
                    }
                }
            }
        }
        val hasCourses = detail.sources.any { !it.classroom }
        if (detail.docs.isNotEmpty()) item(key = "d-h") { SubjectSection("Tài liệu") }
        else if (hasCourses && detail.links.isEmpty() && detail.errors.isEmpty()) {
            item(key = "d-empty") { Muted("Môn này chưa có tài liệu.", Modifier.padding(horizontal = Edge, vertical = 12.dp)) }
        }
        // Documents stay grouped under the canonical merged course section.
        for ((section, docs) in documents) {
            if (section.isNotEmpty()) item(key = "s-$section") {
                Muted(section, Modifier.padding(horizontal = Edge).padding(top = 12.dp))
            }
            item(key = "docs-$section") {
                Flat(docs) { d ->
                    val busy = ui.downloading == (info.id to d.index)
                    Row(
                        Modifier.fillMaxWidth().rowBleed()
                            .clickable(enabled = ui.downloading == null) {
                                val path = d.path
                                if (path != null) openFile(context, path, model::notify)
                                else model.download(d.index) { openFile(context, it, model::notify) }
                            }
                            .heightIn(min = 56.dp)
                            .padding(start = RowPad, end = if (d.path != null) 0.dp else RowPad, top = 10.dp, bottom = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(icon(if (d.path == null) "download" else "file"), null, Modifier.padding(end = 12.dp), tint = MaterialTheme.colorScheme.primary)
                        Column(Modifier.weight(1f)) {
                            Text(d.name)
                            Muted(docRowSubtitle(d, busy))
                            if (busy) {
                                val transfer by model.progress.collectAsState()
                                val fraction = transfer?.takeIf { it.index == d.index }?.let {
                                    progressFor(info.id, it.subject, it.bytes, it.total)
                                }
                                Strokes(Modifier.fillMaxWidth().padding(top = 6.dp), fraction)
                            }
                        }
                        if (d.path != null) LinkButton({ removeDoc = d }) {
                            Text("Xoá", color = MaterialTheme.colorScheme.error)
                        }
                    }
                }
            }
        }
        if (detail.links.isNotEmpty()) {
            item(key = "l-h") { SubjectSection("Liên kết") }
            item(key = "links") {
                // New ones first.
                Flat(detail.links.sortedBy { it.mark.isEmpty() }) { l ->
                    GroupRow(
                        l.name,
                        listOfNotNull(l.mark.takeIf { it.isNotBlank() }, l.section.takeIf { it.isNotBlank() }, l.source.takeIf { it.isNotBlank() })
                            .joinToString(", ")
                            .ifEmpty { null },
                        onClick = { openLink(context, l.url) },
                        titleColor = MaterialTheme.colorScheme.primary,
                        trailing = {
                            Icon(icon("open"), null, Modifier.padding(end = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                        },
                    )
                }
            }
        }
        if (detail.teachers.isNotEmpty()) {
            item(key = "t-h") { SubjectSection("Giảng viên") }
            item(key = "teachers") {
                Flat(detail.teachers) { t ->
                    GroupRow(
                        t.name, t.email,
                        onClick = t.email?.let { e -> { openLink(context, "mailto:$e") } },
                        chevron = t.email != null,
                    )
                }
            }
        }
        // What is done to the subject itself comes after what is in it; ending it is rare, so last and quiet.
        val actions = buildList<Triple<String, String, () -> Unit>> {
            for (src in detail.sources) {
                if (src.url.isNotEmpty()) add(Triple(src.label, "open") { openLink(context, src.url) })
            }
            if (candidates.isNotEmpty()) add(Triple("Gộp với môn khác", "plus") { sheet = SubjectSheet.MERGE })
            if (!ui.sample && detail.sources.size >= 2) add(Triple("Tách nguồn", "close") { sheet = SubjectSheet.SPLIT })
        }
        if (actions.isNotEmpty()) item(key = "actions") {
            Spacer(Modifier.height(16.dp))
            Flat(actions) { (label, name, run) ->
                GroupRow(label, onClick = run, leading = { Icon(icon(name), null, Modifier.size(20.dp)) })
            }
        }
        if (detail.canEnd) item(key = "end") {
            Row(Modifier.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally)) {
                // For a course without an exam, which Lumus cannot tell from one not announced yet.
                if (stage == Stage.WAITING) Pill("Kết thúc hẳn", { model.closeSubject(current) }, height = 44.dp)
                Pill(
                    if (current.ended) "Mở lại môn" else "Không còn buổi học",
                    { if (current.ended) model.setEnded(current) else confirm = true },
                    height = 44.dp,
                )
            }
        }
    }
}

@Composable
private fun SubjectSection(name: String) {
    Spacer(Modifier.height(8.dp))
    FlatHeading(name)
}

fun progressFor(active: String, key: String, bytes: ULong, total: ULong): Float? =
    if (active != key || total == 0uL) null else (bytes.toFloat() / total.toFloat()).coerceIn(0f, 1f)
