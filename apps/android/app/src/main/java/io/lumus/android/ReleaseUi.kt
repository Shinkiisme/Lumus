package io.lumus.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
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
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch

internal data class UpdateAction(val message: String, val label: String, val run: () -> Unit, val error: Boolean = false)

@Composable
internal fun updateAction(updates: UpdateChecker, settings: Boolean = false): UpdateAction? {
    val context = LocalContext.current
    val scope = LocalLifecycleOwner.current.lifecycleScope
    val start = { updates.startUpdate(scope, context) }
    return when (val state = updates.installState) {
        InstallState.Idle -> {
            val v = updates.latest ?: return null
            val label = when {
                !updates.canSelfUpdate -> "Mở trang tải"
                settings -> "Cập nhật lên $v"
                else -> "Cập nhật"
            }
            UpdateAction("Lumus $v đã có, bạn đang dùng ${updates.current}.", label, start)
        }
        is InstallState.Downloading -> UpdateAction(
            "Đang tải Lumus ${state.version}…${state.percent?.let { " $it%" } ?: ""}", "Huỷ", updates::cancelDownload,
        )
        is InstallState.NeedsPermission -> UpdateAction(
            "Cho phép Lumus cài ứng dụng để cập nhật lên ${state.version}.", "Mở cài đặt", start,
        )
        is InstallState.ReadyToInstall -> UpdateAction("Đã tải xong Lumus ${state.version}.", "Cài đặt", start)
        is InstallState.Error -> UpdateAction(state.message, "Thử lại", start, error = true)
    }
}

@Composable
internal fun DownloadLink() {
    val context = LocalContext.current
    LButton("Mở trang tải", { openLink(context, DOWNLOAD_WEB_URL) }, kind = Kind.Quiet)
}

/** Settings rows: automatic checks, check now, and the feedback form. */
@Composable
fun UpdateAndFeedbackRows(onFeedbackSent: () -> Unit = {}) {
    val context = LocalContext.current
    val u = (context.applicationContext as LumusApp).updates
    val scope = rememberCoroutineScope()
    var feedback by remember { mutableStateOf(false) }
    GroupRow(
        "Tự kiểm tra bản mới", "Một lần mỗi ngày, không gửi thông tin cá nhân",
        onClick = u::toggle, leading = { Icon(icon("clock"), null) },
        switchState = u.on,
        trailing = { Switch(checked = u.on, onCheckedChange = null) },
    )
    Hairline(start = Gutter)
    val action = updateAction(u, settings = true)
    GroupRow(
        action?.label ?: "Kiểm tra ngay",
        action?.message ?: if (u.checking) "Đang kiểm tra…" else u.manual ?: "Bạn đang dùng ${u.current}",
        onClick = { if (action != null) action.run() else scope.launch { u.now() } },
        leading = { Icon(icon(if (action != null && !u.canSelfUpdate) "open" else "download"), null) },
        titleColor = if (action?.error == true) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
        trailing = if (action?.error == true) ({ DownloadLink() }) else null,
    )
    Hairline(start = Gutter)
    GroupRow("Góp ý và báo lỗi", "Gửi tới nhà phát triển", onClick = { feedback = true }, leading = { Icon(icon("message"), null) }, chevron = true)
    if (feedback) FeedbackDialog(u.current, onFeedbackSent) { feedback = false }
}

@Composable
private fun FeedbackDialog(version: String, onSent: () -> Unit, close: () -> Unit) {
    var kind by remember { mutableStateOf(FeedbackKind.Bug) }
    var text by remember { mutableStateOf("") }
    var contact by remember { mutableStateOf("") }
    var sending by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    AlertDialog(
        onDismissRequest = { if (!sending) close() },
        containerColor = MaterialTheme.colorScheme.surface,
        title = { Text("Góp ý và báo lỗi") },
        text = {
            FadingColumn(
                color = MaterialTheme.colorScheme.surface,
                contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Segmented(FeedbackKind.entries.map { it.label }, kind.ordinal, { kind = FeedbackKind.entries[it] })
                OutlinedTextField(
                    text, { text = it.take(MAX_NOTE); status = null },
                    Modifier.fillMaxWidth().heightIn(min = 120.dp),
                    label = { Text("Nội dung") },
                    placeholder = { Text(if (kind == FeedbackKind.Bug) "Bạn đang làm gì và điều gì đã xảy ra?" else "Bạn muốn Lumus làm thêm hoặc làm khác đi điều gì?") },
                )
                OutlinedTextField(
                    contact, { contact = it.take(MAX_CONTACT) },
                    Modifier.fillMaxWidth(), singleLine = true,
                    label = { Text("Liên hệ (không bắt buộc)") },
                    placeholder = { Text("Email hoặc Telegram/Discord") },
                )
                status?.let {
                    Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                }
                Muted(
                    "Gửi qua Google Forms, kèm phiên bản $version và máy của bạn (${androidSystem()}). Đừng dán mật khẩu hay mã đăng nhập.",
                    small = true,
                )
            }
        },
        confirmButton = {
            LButton(if (sending) "Đang gửi…" else "Gửi", {
                sending = true
                scope.launch {
                    val ok = sendFeedback(kind, text.trim(), contact.trim(), version)
                    sending = false
                    if (ok) {
                        onSent()
                        close()
                    } else {
                        status = "Không gửi được. Kiểm tra kết nối rồi thử lại."
                    }
                }
            }, kind = Kind.Tint, enabled = text.isNotBlank() && !sending)
        },
        dismissButton = { LButton("Đóng", close, kind = Kind.Quiet, enabled = !sending) },
    )
}
