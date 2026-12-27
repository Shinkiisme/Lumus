package io.lumus.android

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.lumus_core.DownloadedSubject
import uniffi.lumus_core.downloadedSubjects

private sealed interface Ask {
    data object All : Ask
    data object Wipe : Ask
    data class Subject(val row: DownloadedSubject) : Ask
}

internal fun formatBytes(bytes: ULong): String = when {
    bytes >= 1_048_576uL -> "%.1f MiB".format(Locale.US, bytes.toDouble() / 1_048_576.0)
    bytes >= 1024uL -> "%.1f KiB".format(Locale.US, bytes.toDouble() / 1024.0)
    else -> "$bytes byte"
}

internal fun accountsSummary(rows: List<DownloadedSubject>): String =
    if (rows.isEmpty()) "Đăng xuất và xoá dữ liệu trên máy"
    else "${rows.size} môn đã tải · ${formatBytes(rows.sumOf { it.bytes })}"

@Composable
fun AccountsEntryRow(model: LumusModel) {
    var rows by remember { mutableStateOf<List<DownloadedSubject>>(emptyList()) }
    LaunchedEffect(Unit) { rows = withContext(Dispatchers.IO) { downloadedSubjects() } }
    GroupRow(
        "Tài khoản và dữ liệu",
        accountsSummary(rows),
        onClick = { model.go(Screen.Accounts) },
        leading = { Icon(icon("user"), null) },
        chevron = true,
    )
}

/** Settings → "Tài khoản và dữ liệu", matching the desktop's accounts page. */
@Composable
fun AccountsScreen(modifier: Modifier, model: LumusModel) {
    val scope = rememberCoroutineScope()
    var ask by remember { mutableStateOf<Ask?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var rows by remember { mutableStateOf<List<DownloadedSubject>>(emptyList()) }
    suspend fun reload() { rows = withContext(Dispatchers.IO) { downloadedSubjects() } }
    LaunchedEffect(Unit) { reload() }

    fun run(block: suspend () -> String?) = scope.launch {
        busy = true
        val err = block()
        error = err
        if (err == null) reload()
        busy = false
    }

    FadingColumn(modifier) {
        Row(
            Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 6.dp).heightIn(min = 32.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Tài liệu đã tải", Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            if (rows.isNotEmpty()) {
                Muted(formatBytes(rows.sumOf { it.bytes }), small = true)
            }
        }
        if (rows.isEmpty()) {
            Muted("Chưa tải tài liệu nào.")
        } else {
            GroupOf(rows) { row ->
                GroupRow(row.name, "${row.site}, ${row.size}") {
                    LButton("Xoá tất cả", { ask = Ask.Subject(row) }, kind = Kind.Danger, enabled = !busy)
                }
            }
        }
        SectionHeader("Trên máy này")
        Group {
            GroupRow(
                "Đăng xuất tất cả", "Giữ tài liệu, việc cá nhân và tin đã lưu.",
                onClick = { ask = Ask.All }.takeUnless { busy }, leading = { Icon(icon("user"), null) }, chevron = true,
            )
            Hairline(start = Gutter)
            GroupRow(
                "Đăng xuất và xoá dữ liệu trên máy", "Xoá cả tài liệu, việc cá nhân và tin đã lưu. Giữ lại ứng dụng.",
                onClick = { ask = Ask.Wipe }.takeUnless { busy }, leading = { Icon(icon("trash"), null, tint = MaterialTheme.colorScheme.error) },
                titleColor = MaterialTheme.colorScheme.error, chevron = true,
            )
        }
        error?.let { Text(it, Modifier.padding(top = 8.dp), color = MaterialTheme.colorScheme.error) }
    }

    val current = ask ?: return
    val (title, text, action) = when (current) {
        Ask.All -> Triple("Đăng xuất tất cả?", "Xoá mọi phiên Courses, Google Calendar và Classroom, dữ liệu bài tập, lịch thi và thông báo liên quan. Giữ tài liệu đã tải, việc cá nhân và tin trường.", "Đăng xuất")
        Ask.Wipe -> Triple("Xoá dữ liệu trên máy?", "Xoá mọi phiên đăng nhập, tài liệu đã tải, PDF của trường, tin và bộ nhớ đệm OCR, thông báo, việc cá nhân và thiết lập học tập. Ứng dụng quay về màn hình thiết lập. Lịch và lớp trên Google, bài trên Courses vẫn còn. Không thể hoàn tác.", "Xoá")
        is Ask.Subject -> Triple("Xoá tài liệu của môn?", "Xoá ${current.row.size} tài liệu đã tải của ${current.row.name} trên máy này. Bản trên Courses vẫn còn.", "Xoá tất cả")
    }
    AlertDialog(
        onDismissRequest = { ask = null },
        containerColor = MaterialTheme.colorScheme.surface,
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = {
            TextButton({
                ask = null
                when (current) {
                    Ask.All -> run { model.signOutAll() }
                    Ask.Wipe -> run { model.wipeAll() }
                    is Ask.Subject -> run { model.removeSubjectFiles(current.row.id) }
                }
            }) { Text(action, color = MaterialTheme.colorScheme.error) }
        },
        dismissButton = { TextButton({ ask = null }) { Text("Huỷ") } },
    )
}
