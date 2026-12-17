package io.lumus.android

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** Settings rows: automatic checks, check now, and the feedback form. */
@Composable
fun UpdateAndFeedbackRows() {
    val context = LocalContext.current
    val u = (context.applicationContext as LumusApp).updates
    val scope = rememberCoroutineScope()
    var feedback by remember { mutableStateOf(false) }
    GroupRow(
        "Tự kiểm tra bản mới", "Một lần mỗi ngày, không gửi thông tin cá nhân",
        onClick = u::toggle, leading = { Icon(icon("clock"), null) },
        trailing = { Switch(checked = u.on, onCheckedChange = null) },
    )
    Hairline(start = Gutter)
    val found = u.manual?.startsWith("Có bản mới") == true
    GroupRow(
        if (found) "Mở trang tải" else "Kiểm tra ngay",
        if (u.checking) "Đang kiểm tra…" else u.manual ?: "Bạn đang dùng ${u.current}",
        onClick = if (found) ({ openLink(context, RELEASES_PAGE) }) else ({ scope.launch { u.now() } }),
        leading = { Icon(icon(if (found) "open" else "download"), null) },
    )
    Hairline(start = Gutter)
    GroupRow("Góp ý và báo lỗi", "Gửi tới nhà phát triển", onClick = { feedback = true }, leading = { Icon(icon("news"), null) }, chevron = true)
    if (feedback) FeedbackDialog(u.current) { feedback = false }
}

@Composable
private fun FeedbackDialog(version: String, close: () -> Unit) {
    var kind by remember { mutableStateOf(FeedbackKind.Bug) }
    var text by remember { mutableStateOf("") }
    var contact by remember { mutableStateOf("") }
    var sending by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    AlertDialog(
        onDismissRequest = { if (!sending) close() },
        title = { Text("Góp ý và báo lỗi") },
        text = {
            Column {
                Segmented(FeedbackKind.entries.map { it.label }, kind.ordinal, { kind = FeedbackKind.entries[it] })
                OutlinedTextField(
                    text, { text = it.take(MAX_NOTE); status = null },
                    Modifier.fillMaxWidth().heightIn(min = 140.dp).padding(top = 12.dp),
                    placeholder = { Text(if (kind == FeedbackKind.Bug) "Bạn đang làm gì và điều gì đã xảy ra?" else "Bạn muốn Lumus làm thêm hoặc làm khác đi điều gì?") },
                )
                OutlinedTextField(
                    contact, { contact = it.take(MAX_CONTACT) },
                    Modifier.fillMaxWidth().padding(top = 8.dp), singleLine = true,
                    placeholder = { Text("Email hoặc cách liên hệ (không bắt buộc)") },
                )
                Muted(
                    status ?: "Gửi qua Google Forms, kèm phiên bản $version và máy của bạn (${androidSystem()}). Đừng dán mật khẩu hay mã đăng nhập.",
                    Modifier.padding(top = 8.dp), small = true,
                )
            }
        },
        confirmButton = {
            LButton(if (sending) "Đang gửi…" else "Gửi", {
                sending = true
                scope.launch {
                    val ok = sendFeedback(kind, text.trim(), contact.trim(), version)
                    sending = false
                    if (ok) close() else status = "Không gửi được. Kiểm tra kết nối rồi thử lại."
                }
            }, kind = Kind.Tint, enabled = text.isNotBlank() && !sending)
        },
        dismissButton = { LButton("Đóng", close, kind = Kind.Quiet, enabled = !sending) },
    )
}
