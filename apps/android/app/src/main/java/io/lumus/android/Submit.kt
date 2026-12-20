package io.lumus.android

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalBottomSheetProperties
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.io.File
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.FitNhomChoice
import uniffi.lumus_core.FitNhomInfo
import uniffi.lumus_core.SubmitConsent
import uniffi.lumus_core.SubmitForm
import uniffi.lumus_core.SubmitInfo
import uniffi.lumus_core.SubmitOutcome
import uniffi.lumus_core.SubmitReview

const val SUBMIT_MAX_BYTES: Long = 128L * 1024 * 1024

/** A file the student picked: copied into the app cache under its own name, as the core wants a path. */
data class SubmitPicked(val name: String, val path: String)

fun submitCacheRoot(context: Context) = File(context.cacheDir, "submit")

/** Copies the picked document to cache/submit/<n>/<name>; null when it exceeds 128 MiB or cannot be read. */
fun copySubmitPicked(context: Context, uri: Uri, n: Int): SubmitPicked? = try {
    var display: String? = null
    var reportedSize: Long? = null
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
        if (it.moveToFirst()) {
            if (!it.isNull(0)) display = it.getString(0)
            if (!it.isNull(1)) reportedSize = it.getLong(1)
        }
    }
    if (reportedSize != null && reportedSize!! > SUBMIT_MAX_BYTES) {
        null
    } else {
        // The provider chooses DISPLAY_NAME: keep only a plain file name so it cannot leave the cache folder.
        val name = (display ?: uri.lastPathSegment ?: "")
            .substringAfterLast('/').substringAfterLast('\\').trim()
            .takeUnless { it.isEmpty() || it == "." || it == ".." } ?: "tep"
        val slot = File(submitCacheRoot(context), n.toString()).apply { mkdirs() }
        val target = File(slot, name)
        try {
            var total = 0L
            context.contentResolver.openInputStream(uri)!!.use { input ->
                target.outputStream().use { out ->
                    val buf = ByteArray(16384)
                    while (true) {
                        val read = input.read(buf)
                        if (read <= 0) break
                        total += read
                        if (total > SUBMIT_MAX_BYTES) {
                            throw IllegalStateException("File exceeds 128 MiB")
                        }
                        out.write(buf, 0, read)
                    }
                }
            }
            SubmitPicked(name, target.absolutePath)
        } catch (_: Exception) {
            target.delete()
            slot.delete()
            null
        }
    }
} catch (_: Exception) {
    null
}

fun mib(bytes: Long): String = if (bytes >= 1 shl 20) "%.1f MiB".format(bytes / 1048576.0) else "%.0f KiB".format(bytes / 1024.0)

/** "Nộp bài" on a deadline's detail: opens the submit sheet. Only assignments are submitted here. */
@Composable
fun SubmitEntry(d: Deadline, model: LumusModel, primary: Boolean = false) {
    if (d.quiz || d.site == PERSONAL) return
    LButton(
        "Nộp bài",
        { if (model.sampling) model.notify("Đang xem dữ liệu mẫu, không nộp bài thật.") else model.openSubmit(d) },
        Modifier.fillMaxWidth(),
        kind = if (primary) Kind.Primary else Kind.Tint,
    )
}

sealed interface SubmitStep {
    data object Compose : SubmitStep
    data class Review(val review: SubmitReview, val draft: Boolean, val added: List<SubmitPicked>) : SubmitStep
    data class Done(val outcome: SubmitOutcome) : SubmitStep
}

data class SubmitSession(
    val deadline: Deadline,
    val form: SubmitForm? = null,
    val error: String? = null,
    val busy: Boolean = false,
    val step: SubmitStep = SubmitStep.Compose,
    val text: String = "",
    val picked: List<SubmitPicked> = emptyList(),
    val removed: List<String> = emptyList(),
    val fitnhomKind: FitNhomChoice? = null,
    val fitnhomMembers: List<ULong> = emptyList(),
    val fitnhomQuery: String = "",
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SubmitSheet(session: SubmitSession, model: LumusModel) {
    val context = LocalContext.current
    val d = session.deadline
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = true, confirmValueChange = { !session.busy })

    val chooser = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        model.addSubmitFiles(uris)
    }

    ModalBottomSheet(
        onDismissRequest = { model.closeSubmit() },
        sheetState = state,
        properties = ModalBottomSheetProperties(shouldDismissOnBackPress = !session.busy),
        containerColor = MaterialTheme.colorScheme.surface,
    ) {
        FadingColumn(
            color = MaterialTheme.colorScheme.surface,
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text("Nộp bài", style = MaterialTheme.typography.titleLarge)
            Muted(d.title)
            val info = session.form?.info()
            val outcome = (session.step as? SubmitStep.Done)?.outcome
            if ((info == null && session.error == null) || session.busy) {
                LinearProgressIndicator(Modifier.fillMaxWidth())
            }
            when {
                outcome != null -> {
                    Text(outcome.message)
                    LButton("Xong", { model.closeSubmit() }, Modifier.fillMaxWidth())
                }
                info == null || info.webUrl != null -> {
                    if (info == null && session.error == null) Muted("Đang kiểm tra quyền nộp bài trên Courses…")
                    session.error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                    if (info?.webUrl != null) Muted(
                        when {
                            info.needsRelogin -> "Kết nối lại FIT một lần trong Cài đặt để chọn bài nhóm và nộp ngay trong Lumus, hoặc mở trên Courses."
                            info.fitnhom -> "Bài này chọn làm một mình hoặc theo nhóm và đọc cam kết trên Courses."
                            else -> "Bài này dùng biểu mẫu chưa hỗ trợ trong Lumus."
                        },
                    )
                    val url = info?.webUrl ?: d.page
                    if (info != null || session.error != null) {
                        if (url.isNotEmpty()) LButton("Mở trên Courses", { openLink(context, url) }, Modifier.fillMaxWidth(), leading = icon("open"))
                    }
                }
                session.step is SubmitStep.Review -> ReviewStep(
                    info, session.step, session.removed, session.fitnhomKind, session.fitnhomMembers,
                    session.error, session.busy, model::backSubmitToCompose, model::sendSubmit,
                )
                else -> ComposeStep(
                    info, session.text, model::setSubmitText, session.picked, session.removed,
                    session.fitnhomKind, session.fitnhomMembers, session.fitnhomQuery,
                    onFitNhomKind = model::setSubmitFitNhomKind,
                    onFitNhomQuery = model::setSubmitFitNhomQuery,
                    onFitNhomToggle = model::toggleSubmitFitNhomMember,
                    session.error, session.busy,
                    onToggleRemove = model::toggleSubmitRemove,
                    onRemovePicked = model::removeSubmitPicked,
                    pick = { chooser.launch(arrayOf("*/*")) },
                    review = model::reviewSubmit,
                    open = { openLink(context, d.page) },
                    hasPage = d.page.isNotEmpty(),
                )
            }
        }
    }
}

@Composable
private fun ComposeStep(
    info: SubmitInfo, text: String, onText: (String) -> Unit, picked: List<SubmitPicked>, removed: List<String>,
    fitnhomKind: FitNhomChoice?, fitnhomMembers: List<ULong>, fitnhomQuery: String,
    onFitNhomKind: (FitNhomChoice) -> Unit, onFitNhomQuery: (String) -> Unit, onFitNhomToggle: (ULong) -> Unit,
    error: String?, busy: Boolean, onToggleRemove: (String) -> Unit, onRemovePicked: (SubmitPicked) -> Unit,
    pick: () -> Unit, review: (Boolean) -> Unit, open: () -> Unit, hasPage: Boolean,
) {
    val limits = buildList {
        add("Tối đa ${info.maxFiles} tệp, tổng 128 MiB")
        if (info.maxBytes > 0uL) add("mỗi tệp ${mib(info.maxBytes.toLong())}")
        if (info.extensions.isNotBlank()) add("loại ${info.extensions}")
        if (info.maxWords > 0uL) add("văn bản tối đa ${info.maxWords} từ")
    }.joinToString(", ")
    if (info.group) Muted("Bài nhóm: thay đổi nội dung ảnh hưởng cả nhóm.")
    info.fitnhomInfo?.let { fit ->
        FitNhomPicker(fit, fitnhomKind, fitnhomMembers, fitnhomQuery, busy, onFitNhomKind, onFitNhomQuery, onFitNhomToggle)
    }
    if (info.allowText) OutlinedTextField(text, onText, Modifier.fillMaxWidth(), label = { Text("Nội dung") }, minLines = 4)
    if (info.files.isNotEmpty() || picked.isNotEmpty()) {
        Group {
            info.files.forEachIndexed { i, name ->
                if (i > 0) Hairline(start = Gutter)
                val gone = name in removed
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Gutter, end = 4.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        if (gone) "$name (sẽ bỏ)" else name,
                        Modifier.weight(1f),
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        color = if (gone) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                    )
                    TextButton({ onToggleRemove(name) }) { Text(if (gone) "Giữ lại" else "Bỏ tệp") }
                }
            }
            picked.forEachIndexed { i, p ->
                if (i > 0 || info.files.isNotEmpty()) Hairline(start = Gutter)
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Gutter, end = 4.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("${p.name} (mới)", Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis)
                    TextButton({ onRemovePicked(p) }) { Text("Bỏ") }
                }
            }
        }
    }
    LButton("Chọn tệp", pick, Modifier.fillMaxWidth(), kind = Kind.Tint, leading = icon("plus"), enabled = !busy)
    Muted(limits, small = true)
    error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    if (info.draftEnabled) LButton("Lưu nháp", { review(true) }, Modifier.fillMaxWidth(), kind = Kind.Tint, enabled = !busy)
    LButton("Nộp bài", { review(false) }, Modifier.fillMaxWidth(), enabled = !busy)
    if (hasPage) TextButton(open, Modifier.fillMaxWidth()) { Text("Mở trên Courses") }
}

@Composable
private fun FitNhomPicker(
    fit: FitNhomInfo,
    kind: FitNhomChoice?,
    members: List<ULong>,
    query: String,
    busy: Boolean,
    onKind: (FitNhomChoice) -> Unit,
    onQuery: (String) -> Unit,
    onToggle: (ULong) -> Unit,
) {
    Text("Thành viên nhóm", style = MaterialTheme.typography.titleMedium)
    Muted("Bắt buộc chọn hình thức nộp bài.", small = true)
    Group {
        listOf(
            FitNhomChoice.SOLO to "Em làm một mình",
            FitNhomChoice.GROUP to "Bài nhóm",
        ).forEachIndexed { idx, (choice, label) ->
            if (idx > 0) Hairline(start = Gutter)
            val selected = kind == choice
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .selectable(selected = selected, enabled = !busy, role = Role.RadioButton) { onKind(choice) }
                    .padding(horizontal = Gutter),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(selected = selected, onClick = null, enabled = !busy)
                Text(label, Modifier.padding(start = 8.dp))
            }
        }
    }
    if (kind == FitNhomChoice.GROUP) {
        val chosen = fit.options.filter { it.id in members }
        if (chosen.isEmpty()) {
            Muted("Chưa chọn bạn nào.", small = true)
        } else {
            Group {
                chosen.forEachIndexed { i, m ->
                    if (i > 0) Hairline(start = Gutter)
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Gutter, end = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(m.label, Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        TextButton({ onToggle(m.id) }, enabled = !busy) { Text("Bỏ") }
                    }
                }
            }
        }
        OutlinedTextField(
            query,
            onQuery,
            Modifier.fillMaxWidth(),
            label = { Text("Gõ MSSV hoặc họ tên…") },
            singleLine = true,
            enabled = !busy,
        )
        val key = searchKey(query)
        val filtered = fit.options.filter { key.isEmpty() || key in searchKey(it.label) }
        val shown = filtered.take(10)
        if (shown.isEmpty()) {
            Muted("Không tìm thấy bạn cùng lớp phù hợp.", small = true)
        } else {
            Group {
                shown.forEachIndexed { i, m ->
                    if (i > 0) Hairline(start = Gutter)
                    Confirm(m.label, m.id in members) { onToggle(m.id) }
                }
            }
            if (filtered.size > shown.size) {
                Muted("Còn ${filtered.size - shown.size} bạn khác. Gõ tên hoặc MSSV để lọc thêm.", small = true)
            }
        }
    }
}

private fun fitnhomSummary(fit: FitNhomInfo, kind: FitNhomChoice?, members: List<ULong>): String = when (kind) {
    FitNhomChoice.SOLO -> "Em làm một mình"
    FitNhomChoice.GROUP -> "Bài nhóm: " + fit.options.filter { it.id in members }.joinToString(", ") { it.label }
    null -> "Chưa chọn"
}

@Composable
private fun ReviewStep(
    info: SubmitInfo, s: SubmitStep.Review, removed: List<String>,
    fitnhomKind: FitNhomChoice?, fitnhomMembers: List<ULong>,
    error: String?, busy: Boolean, back: () -> Unit, send: (SubmitConsent) -> Unit,
) {
    val overwrites = s.review.overwrites()
    val sizes = s.review.sizes()
    var sure by remember { mutableStateOf(false) }
    var overwrite by remember { mutableStateOf(false) }
    var group by remember { mutableStateOf(false) }
    var statement by remember { mutableStateOf(false) }
    Text(if (s.draft) "Xem lại trước khi lưu nháp" else "Xem lại trước khi nộp", style = MaterialTheme.typography.titleMedium)
    info.fitnhomInfo?.let { fit ->
        val normNew = if (fitnhomKind == FitNhomChoice.GROUP) fitnhomMembers.distinct().sorted() else emptyList()
        val changed = fitnhomKind != fit.selectedKind || normNew != fit.selectedMembers.distinct().sorted()
        Group {
            Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Thành viên nhóm", style = MaterialTheme.typography.labelLarge)
                if (changed && fit.selectedKind != null) {
                    Text(
                        "Cũ: " + fitnhomSummary(fit, fit.selectedKind, fit.selectedMembers),
                        color = MaterialTheme.colorScheme.error,
                    )
                }
                Text(fitnhomSummary(fit, fitnhomKind, normNew))
            }
        }
    }
    val kept = info.files.filter { it !in removed }
    if (kept.isNotEmpty() || s.added.isNotEmpty() || removed.isNotEmpty()) {
        Group {
            Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                kept.forEach { Text("Giữ: $it") }
                s.added.forEachIndexed { i, p -> Text("Thêm: ${p.name}" + sizes.getOrNull(i)?.let { " (${mib(it.toLong())})" }.orEmpty()) }
                removed.forEach { Text("Bỏ: $it", color = MaterialTheme.colorScheme.error) }
            }
        }
    }
    info.statement?.let { Muted(it) }
    Confirm("Tôi đã xem lại và muốn ${if (s.draft) "lưu nháp" else "nộp bài"}.", sure) { sure = it }
    if (overwrites) Confirm("Thay nội dung đã lưu trên Courses.", overwrite) { overwrite = it }
    if (info.group) Confirm("Đây là bài nhóm, thay đổi áp dụng cho cả nhóm.", group) { group = it }
    if (info.statement != null) Confirm("Tôi đồng ý với cam kết ở trên.", statement) { statement = it }
    error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    val ready = sure && (overwrite || !overwrites) && (group || !info.group) && (statement || info.statement == null)
    LButton(if (s.draft) "Lưu nháp" else "Nộp bài", { send(SubmitConsent(sure, group, overwrite, statement)) },
        Modifier.fillMaxWidth(), enabled = ready && !busy)
    LButton("Quay lại sửa", back, Modifier.fillMaxWidth(), kind = Kind.Quiet, enabled = !busy)
}

@Composable
private fun Confirm(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).toggleable(checked, role = Role.Checkbox, onValueChange = onChange),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked, null)
        Text(label, Modifier.padding(start = 8.dp))
    }
}
