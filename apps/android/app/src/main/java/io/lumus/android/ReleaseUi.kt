package io.lumus.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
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
internal fun updateAction(updates: UpdateChecker): UpdateAction? {
    val context = LocalContext.current
    val scope = LocalLifecycleOwner.current.lifecycleScope
    val start = { updates.startUpdate(scope, context) }
    return when (val state = updates.installState) {
        InstallState.Idle -> {
            val v = updates.latest ?: return null
            val label = if (updates.canSelfUpdate) "Cập nhật ngay" else "Mở trang tải"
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

/** The one line at the top of Cài đặt while a new version is waiting; nothing otherwise. */
@Composable
fun UpdateNotice() {
    val u = (LocalContext.current.applicationContext as LumusApp).updates
    val action = updateAction(u) ?: return
    Column(Modifier.padding(horizontal = Edge, vertical = 8.dp)) {
        Text(
            action.message, style = MaterialTheme.typography.titleMedium,
            color = if (action.error) MaterialTheme.colorScheme.error else lumus.ink,
        )
        val download = u.installState as? InstallState.Downloading
        if (download != null) {
            val percent = download.percent
            if (percent == null) LinearProgressIndicator(Modifier.fillMaxWidth())
            else LinearProgressIndicator(progress = { percent / 100f }, modifier = Modifier.fillMaxWidth())
        }
        LButton(action.label, action.run, Modifier.fillMaxWidth().padding(top = 8.dp), kind = Kind.Primary)
        if (action.error) DownloadLink()
    }
}

/** Under Nâng cao: check by hand, or stop the daily check. */
@Composable
fun UpdateChecks() {
    val u = (LocalContext.current.applicationContext as LumusApp).updates
    val scope = rememberCoroutineScope()
    Column(Modifier.flatInset()) {
        GroupRow(
            if (u.checking) "Đang kiểm tra…" else "Kiểm tra ngay",
            u.manual ?: "Bạn đang dùng ${u.current}",
            onClick = { scope.launch { u.now() } },
            leading = { Icon(icon("download"), null) },
        )
        if (u.checking) LinearProgressIndicator(Modifier.fillMaxWidth())
        GroupRow(
            "Tự kiểm tra bản mới", "Một lần mỗi ngày, không gửi thông tin cá nhân",
            onClick = u::toggle, leading = { Icon(icon("clock"), null) },
            switchState = u.on,
            trailing = { Switch(checked = u.on, onCheckedChange = null) },
        )
    }
}

@Composable
fun FeedbackRow(onFeedbackSent: () -> Unit = {}) {
    val u = (LocalContext.current.applicationContext as LumusApp).updates
    var feedback by remember { mutableStateOf(false) }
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
                LumusTextField(
                    text,
                    { text = it.take(MAX_NOTE); status = null },
                    Modifier.fillMaxWidth(),
                    label = "Nội dung",
                    placeholder = if (kind == FeedbackKind.Bug) "Bạn đang làm gì và điều gì đã xảy ra?" else "Bạn muốn Lumus làm thêm hoặc làm khác đi điều gì?",
                    minLines = 4,
                    nested = true,
                )
                LumusTextField(
                    contact,
                    { contact = it.take(MAX_CONTACT) },
                    Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = "Liên hệ (không bắt buộc)",
                    placeholder = "Email hoặc Telegram/Discord",
                    nested = true,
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
