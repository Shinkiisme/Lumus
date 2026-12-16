package io.lumus.android

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.webkit.MimeTypeMap
import android.widget.Toast
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import java.io.File
import uniffi.lumus_core.SubjectInfo

/** Opens a downloaded document in whichever app handles its type. */
fun openFile(context: Context, path: String) {
    val file = File(path)
    val uri = FileProvider.getUriForFile(context, context.packageName + ".files", file)
    val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()) ?: "*/*"
    try {
        context.startActivity(
            Intent(Intent.ACTION_VIEW).setDataAndType(uri, type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),
        )
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(context, "Máy chưa có ứng dụng mở được tệp này.", Toast.LENGTH_LONG).show()
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SubjectsTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val list = ui.subjects
    val current = list?.current.orEmpty()
    val term = ui.subjectTerm ?: current
    // Newest term first; courses that name no term come last.
    val terms = list?.subjects.orEmpty().map { it.term }.plus(current).distinct()
        .sortedWith(compareByDescending<String> { it.isNotEmpty() }.thenByDescending { it })
    val shown = list?.subjects.orEmpty().filter { it.term == term }
    PullToRefreshBox(isRefreshing = ui.subjectsLoading, onRefresh = { model.loadSubjects(true) }, modifier = modifier) {
        LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            item(key = "terms") {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (t in terms) {
                        FilterChip(
                            selected = t == term,
                            onClick = { model.chooseTerm(t) },
                            label = { Text(if (t.isEmpty()) "Chưa rõ kỳ" else "HK " + t.substringAfter('/') + " · " + t.substringBefore('/')) },
                        )
                    }
                }
            }
            items(list?.errors.orEmpty(), key = { "err-$it" }) { Text(it, color = MaterialTheme.colorScheme.error) }
            if (list != null && shown.isEmpty() && !ui.subjectsLoading) {
                item(key = "empty") {
                    Text(
                        if (ui.sites.none { it.signedIn }) "Đăng nhập Courses để xem môn học." else "Không có môn nào trong kỳ này.",
                        Modifier.padding(vertical = 24.dp),
                    )
                }
            }
            items(shown, key = { it.id }) { s -> SubjectRow(s) { model.openSubject(s) } }
        }
    }
}

@Composable
private fun SubjectRow(s: SubjectInfo, onClick: () -> Unit) {
    Card(Modifier.fillMaxWidth().clickable(onClick = onClick)) {
        Column(Modifier.padding(16.dp)) {
            Text(s.name, fontWeight = FontWeight.SemiBold)
            Muted(listOfNotNull(s.short, "Courses ${s.site}", if (s.saved > 0u) "${s.saved} tệp đã tải" else null).joinToString(" · "))
        }
    }
}

@Composable
fun SubjectScreen(info: SubjectInfo, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val detail = ui.subject?.takeIf { it.id == info.id }
    LazyColumn(modifier, contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item(key = "head") {
            Column {
                Text(info.name, style = MaterialTheme.typography.headlineSmall)
                Muted(listOf(info.short, "Courses ${info.site}").joinToString(" · "))
                detail?.let { TextButton(onClick = { openLink(context, it.page) }) { Text("Mở trên Courses") } }
            }
        }
        if (detail == null) {
            item(key = "loading") { Muted(if (ui.subjectLoading) "Đang tải tài liệu…" else "Không tải được môn học.") }
            return@LazyColumn
        }
        items(detail.errors, key = { "e-$it" }) { Text(it, color = MaterialTheme.colorScheme.error) }
        if (detail.teachers.isNotEmpty()) {
            item(key = "t-h") { SectionTitle("Giảng viên") }
            items(detail.teachers, key = { "t-" + it.name }) { t ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(t.name, Modifier.weight(1f))
                    t.email?.let { mail -> TextButton(onClick = { openLink(context, "mailto:$mail") }) { Text(mail) } }
                }
            }
        }
        item(key = "d-h") { SectionTitle("Tài liệu") }
        if (detail.docs.isEmpty()) item(key = "d-empty") { Muted("Môn này chưa có tệp tài liệu.") }
        // Documents stay grouped under the course section they were posted in.
        for ((section, docs) in detail.docs.groupBy { it.section }) {
            if (section.isNotEmpty()) item(key = "s-$section") { Muted(section, Modifier.padding(top = 8.dp)) }
            items(docs, key = { "d-" + it.index }) { d ->
                val busy = ui.downloading == d.index
                Card(
                    Modifier.fillMaxWidth().clickable(enabled = ui.downloading == null) {
                        val path = d.path
                        if (path != null) openFile(context, path) else model.download(d.index) { openFile(context, it) }
                    },
                ) {
                    Row(Modifier.padding(start = 16.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(d.name)
                            Muted(
                                d.size + when {
                                    busy -> " · Đang tải…"
                                    d.path != null -> " · Đã tải"
                                    else -> ""
                                },
                            )
                        }
                        if (d.path != null) TextButton(onClick = { model.removeDoc(d.index) }) {
                            Text("Xoá", color = MaterialTheme.colorScheme.error)
                        }
                    }
                }
            }
        }
        if (detail.links.isNotEmpty()) {
            item(key = "l-h") { SectionTitle("Liên kết") }
            items(detail.links, key = { "l-" + it.url }) { l ->
                Card(Modifier.fillMaxWidth().clickable { openLink(context, l.url) }) {
                    Column(Modifier.padding(16.dp)) {
                        Text(l.name)
                        if (l.section.isNotEmpty()) Muted(l.section)
                    }
                }
            }
        }
    }
}
