package io.lumus.android

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.webkit.MimeTypeMap
import android.widget.Toast
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.clickable
import androidx.compose.ui.draw.rotate
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import java.io.File
import uniffi.lumus_core.DocInfo
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.SubjectInfo

internal fun subjectsEmptyText(sites: List<SiteInfo>, hasQuery: Boolean): String = when {
    hasQuery -> "Không tìm thấy kết quả."
    sites.isNotEmpty() && sites.none { it.enabled } -> "Đã tắt đồng bộ Courses. Bật lại trong Cài đặt để xem môn học."
    sites.none { it.enabled && it.signedIn } -> "Đăng nhập Courses để xem môn học."
    else -> "Không có môn nào trong kỳ này."
}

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
        Modifier.fillMaxWidth().clip(MaterialTheme.shapes.medium)
            .then(if (canChoose) Modifier.clickable(role = Role.Button) { open = true } else Modifier)
            .heightIn(min = 48.dp),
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
fun SubjectsTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val list = ui.subjects
    val current = list?.current.orEmpty()
    val counts = remember(list, ui.classroom) {
        list?.subjects.orEmpty().groupingBy { it.term }.eachCount().toMutableMap().apply {
            this[current] = getOrDefault(current, 0) + ui.classroom.classes.count { it.follow }
        }
    }
    val term = ui.subjectTerm?.takeIf { it in counts } ?: current
    val query = searchKey(ui.query.orEmpty())
    val shown = remember(list, term, query) {
        list?.subjects.orEmpty().filter {
            it.term == term && (query.isEmpty() || query in searchKey("${it.name} ${it.short} ${it.listCode}"))
        }
    }
    val classes = remember(ui.classroom, query, term, current) {
        ui.classroom.classes.filter { c ->
            c.follow && term == current && (query.isEmpty() || query in searchKey(c.name) ||
                c.work.any { query in searchKey(it.title) })
        }
    }
    PullToRefreshBox(isRefreshing = ui.subjectsLoading || ui.classroomBusy, onRefresh = {
        model.loadSubjects(true)
        model.refreshClassroom()
    }, modifier = modifier) {
        FadingList(Modifier.fillMaxSize(), contentPadding = pagePadding(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            // Keep the first key stable while the cached catalog is loading.
            item(key = "terms") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (list != null && list.subjects.isNotEmpty()) {
                        TermPicker(term, current, counts, shown.size + classes.size, model::chooseTerm)
                    }
                    LButton(
                        if (ui.pdfLoading) "Đang mở…" else "Chương trình đào tạo",
                        {
                            model.schoolDocument(true) {
                                if (it.startsWith("https://")) openLink(context, it)
                                else openFile(context, it, model::notify)
                            }
                        },
                        kind = Kind.Tint, leading = icon("file"),
                    )
                }
            }
            if (list == null && ui.subjectsLoading) {
                item(key = "loading") {
                    Column(Modifier.padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        LinearProgressIndicator(Modifier.fillMaxWidth())
                        Note("Đang tải danh sách môn…")
                    }
                }
            }
            items(list?.errors.orEmpty(), key = { "err-$it" }) { Text(it, color = MaterialTheme.colorScheme.error) }
            if (classes.isNotEmpty()) item(key = "classroom") { ClassroomSubjects(classes) }
            if (list != null && shown.isEmpty() && classes.isEmpty() && !ui.subjectsLoading) {
                item(key = "empty") {
                    Empty("book", if (ui.classroom.email.isNotEmpty() && query.isBlank() && list.subjects.isEmpty())
                            "Chưa theo dõi lớp nào. Chọn lớp trong Cài đặt → Google Classroom."
                        else subjectsEmptyText(ui.sites, query.isNotEmpty()))
                }
            }
            if (shown.isNotEmpty()) item(key = "subjects") {
                val reduced = LocalReducedMotion.current
                AnimatedContent(
                    targetState = term to shown,
                    contentKey = { it.first },
                    transitionSpec = {
                        fadeIn(tween(fadeDuration(Motion.MediumMs, reduced))) togetherWith
                            fadeOut(tween(fadeDuration(120, reduced)))
                    },
                    label = "subjectsTerm",
                ) { (_, subjectsInTerm) ->
                    GroupOf(subjectsInTerm) { s ->
                        GroupRow(
                            s.name,
                            listOfNotNull(s.listCode.takeIf { it.isNotBlank() }, s.site, if (s.ended) "Đã kết thúc" else null, if (s.saved > 0u) "${s.saved} tệp đã tải" else null).joinToString(", "),
                            onClick = { model.openSubject(s) }, chevron = true,
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun SubjectScreen(info: SubjectInfo, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val current = ui.subjects?.subjects?.find { it.id == info.id } ?: info
    var confirm by remember(info.id) { mutableStateOf(false) }
    var removeDoc by remember(info.id) { mutableStateOf<DocInfo?>(null) }
    if (confirm) AlertDialog(
        onDismissRequest = { confirm = false },
        containerColor = MaterialTheme.colorScheme.surface,
        title = { Text("Kết thúc môn học?") },
        text = { Text("Ẩn các buổi học và học bù từ hôm nay nếu khớp mã môn và học kỳ. Lịch thi, hạn nộp và tài liệu vẫn được giữ.") },
        confirmButton = { TextButton({ confirm = false; model.setEnded(current) }) { Text("Kết thúc") } },
        dismissButton = { TextButton({ confirm = false }) { Text("Huỷ") } },
    )
    removeDoc?.let { doc ->
        AlertDialog(
            onDismissRequest = { removeDoc = null },
            containerColor = MaterialTheme.colorScheme.surface,
            title = { Text("Xoá tệp trên máy?") },
            text = { Text("Xoá tệp ${doc.name} khỏi máy này? Bạn có thể tải lại trên Courses.") },
            confirmButton = {
                TextButton({ removeDoc = null; model.removeDoc(doc.index) }) {
                    Text("Xoá trên máy", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = { TextButton({ removeDoc = null }) { Text("Huỷ") } },
        )
    }
    val detail = ui.subject?.takeIf { it.id == info.id }
    val documents = remember(detail) { detail?.docs.orEmpty().groupBy { it.section } }
    FadingList(modifier, contentPadding = pagePadding(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item(key = "head") {
            Column {
                Text(info.name, style = MaterialTheme.typography.headlineSmall)
                Muted(listOf(info.short, "Courses ${info.site}").joinToString(", "))
                FlowRow(
                    Modifier.padding(top = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    detail?.takeIf { it.page.isNotEmpty() }?.let {
                        LButton("Mở trên Courses", { openLink(context, it.page) }, kind = Kind.Tint, leading = icon("open"))
                    }
                    LButton(
                        if (current.ended) "Mở lại môn" else "Đánh dấu đã kết thúc",
                        { if (current.ended) model.setEnded(current) else confirm = true },
                        kind = Kind.Quiet,
                    )
                }
            }
        }
        if (detail == null) {
            item(key = "loading") {
                if (ui.subjectLoading) {
                    Column(Modifier.padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        LinearProgressIndicator(Modifier.fillMaxWidth())
                        Muted("Đang tải tài liệu…")
                    }
                } else {
                    Muted("Không tải được môn học.")
                }
            }
            return@FadingList
        }
        items(detail.errors, key = { "e-$it" }) { Text(it, color = MaterialTheme.colorScheme.error) }
        if (detail.teachers.isNotEmpty()) {
            item(key = "t-h") { SectionHeader("Giảng viên") }
            item(key = "teachers") {
                GroupOf(detail.teachers) { t ->
                    GroupRow(
                        t.name, t.email,
                        onClick = t.email?.let { e -> { openLink(context, "mailto:$e") } },
                        chevron = t.email != null,
                    )
                }
            }
        }
        if (detail.docs.isNotEmpty()) item(key = "d-h") { SectionHeader("Tài liệu") }
        else if (detail.links.isEmpty() && detail.errors.isEmpty()) item(key = "d-empty") { Muted("Môn này chưa có tài liệu.") }
        // Documents stay grouped under the course section they were posted in.
        for ((section, docs) in documents) {
            if (section.isNotEmpty()) item(key = "s-$section") { Muted(section, Modifier.padding(top = 8.dp)) }
            item(key = "docs-$section") {
                GroupOf(docs) { d ->
                    val busy = ui.downloading == (info.id to d.index)
                    Row(
                        Modifier.fillMaxWidth()
                            .clickable(enabled = ui.downloading == null) {
                                val path = d.path
                                if (path != null) openFile(context, path, model::notify)
                                else model.download(d.index) { openFile(context, it, model::notify) }
                            }
                            .heightIn(min = 56.dp)
                            .padding(start = Gutter, end = if (d.path != null) 4.dp else Gutter, top = 10.dp, bottom = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(icon(if (d.path == null) "download" else "file"), null, Modifier.padding(end = 12.dp), tint = MaterialTheme.colorScheme.primary)
                        Column(Modifier.weight(1f)) {
                            Text(d.name)
                            Muted(
                                d.size + when {
                                    busy -> ", Đang tải…"
                                    d.path != null -> ", Đã tải"
                                    else -> ""
                                },
                            )
                            if (busy) {
                                val transfer by model.progress.collectAsState()
                                val fraction = transfer?.takeIf { it.index == d.index }?.let {
                                    progressFor(info.id, it.subject, it.bytes, it.total)
                                }
                                if (fraction == null) LinearProgressIndicator(Modifier.fillMaxWidth().padding(top = 6.dp))
                                else LinearProgressIndicator(progress = { fraction }, modifier = Modifier.fillMaxWidth().padding(top = 6.dp))
                            }
                        }
                        if (d.path != null) TextButton(onClick = { removeDoc = d }) {
                            Text("Xoá", color = MaterialTheme.colorScheme.error)
                        }
                    }
                }
            }
        }
        if (detail.links.isNotEmpty()) {
            item(key = "l-h") { SectionHeader("Liên kết") }
            item(key = "links") {
                GroupOf(detail.links) { l ->
                    GroupRow(
                        l.name, l.section.ifEmpty { null },
                        onClick = { openLink(context, l.url) },
                        titleColor = MaterialTheme.colorScheme.primary,
                        trailing = {
                            Icon(icon("open"), null, Modifier.padding(end = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                        },
                    )
                }
            }
        }
    }
}

fun progressFor(active: String, key: String, bytes: ULong, total: ULong): Float? =
    if (active != key || total == 0uL) null else (bytes.toFloat() / total.toFloat()).coerceIn(0f, 1f)
