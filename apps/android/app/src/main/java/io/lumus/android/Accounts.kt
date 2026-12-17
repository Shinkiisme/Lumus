package io.lumus.android

import android.content.Context
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.lumus_core.DownloadedSubject
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.downloadedSubjects
import uniffi.lumus_core.removeDownloadedSubject
import uniffi.lumus_core.signOutAll
import uniffi.lumus_core.signOutAndWipe

private sealed interface Ask {
    data object All : Ask
    data object Wipe : Ask
    data class Subject(val row: DownloadedSubject) : Ask
}

/** Settings → "Tài khoản và dữ liệu", the same choices as the desktop's. */
@Composable
fun AccountsSection(model: LumusModel) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var ask by remember { mutableStateOf<Ask?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var rows by remember { mutableStateOf<List<DownloadedSubject>>(emptyList()) }
    suspend fun reload() { rows = withContext(Dispatchers.IO) { downloadedSubjects() } }
    LaunchedEffect(Unit) { reload() }

    fun run(wipe: Boolean, block: () -> Unit) = scope.launch {
        busy = true
        error = try {
            withContext(Dispatchers.IO) {
                block()
                if (wipe) context.getSharedPreferences("inbox", Context.MODE_PRIVATE).edit().clear().commit()
            }
            model.accountsChanged(wipe)
            reload()
            null
        } catch (e: LumusException) {
            e.message ?: "Chưa xoá được."
        }
        busy = false
    }

    SectionHeader("Tài khoản và dữ liệu")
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
    SectionHeader("Tài liệu đã tải")
    if (rows.isEmpty()) Muted("Chưa tải tài liệu nào.") else Group {
        rows.forEachIndexed { i, row ->
            if (i > 0) Hairline(start = Gutter)
            GroupRow(row.name, "${row.site}, ${row.size}") {
                LButton("Xoá tất cả", { ask = Ask.Subject(row) }, kind = Kind.Danger, enabled = !busy)
            }
        }
    }

    val current = ask ?: return
    val (title, text, action) = when (current) {
        Ask.All -> Triple("Đăng xuất tất cả?", "Xoá mọi phiên Courses và Google, dữ liệu bài tập, lịch thi và thông báo liên quan. Giữ tài liệu đã tải, việc cá nhân và tin trường.", "Đăng xuất")
        Ask.Wipe -> Triple("Xoá dữ liệu trên máy?", "Xoá mọi phiên đăng nhập, tài liệu đã tải, PDF của trường, tin và bộ nhớ đệm OCR, thông báo, việc cá nhân và thiết lập học tập. Ứng dụng quay về màn hình thiết lập. Lịch trên Google và bài trên Courses vẫn còn. Không thể hoàn tác.", "Xoá")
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
                    Ask.All -> run(false) { signOutAll() }
                    Ask.Wipe -> run(true) { signOutAndWipe() }
                    is Ask.Subject -> run(false) { removeDownloadedSubject(current.row.id) }
                }
            }) { Text(action, color = MaterialTheme.colorScheme.error) }
        },
        dismissButton = { TextButton({ ask = null }) { Text("Huỷ") } },
    )
}
