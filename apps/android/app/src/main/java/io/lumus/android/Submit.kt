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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.SubmitConsent
import uniffi.lumus_core.SubmitForm
import uniffi.lumus_core.SubmitInfo
import uniffi.lumus_core.SubmitOutcome
import uniffi.lumus_core.SubmitReview
import uniffi.lumus_core.submitInspect

/** A file the student picked: copied into the app cache under its own name, as the core wants a path. */
private data class Picked(val name: String, val path: String)

private fun cacheRoot(context: Context) = File(context.cacheDir, "submit")

/** Copies the picked document to cache/submit/<n>/<name>; null when it cannot be read. */
private fun copyPicked(context: Context, uri: Uri, n: Int): Picked? = try {
    // The provider chooses DISPLAY_NAME: keep only a plain file name so it cannot leave the cache folder.
    val name = (context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { if (it.moveToFirst()) it.getString(0) else null }
        ?: uri.lastPathSegment ?: "")
        .substringAfterLast('/').substringAfterLast('\\').trim()
        .takeUnless { it.isEmpty() || it == "." || it == ".." } ?: "tep"
    val target = File(File(cacheRoot(context), n.toString()).apply { mkdirs() }, name)
    context.contentResolver.openInputStream(uri)!!.use { input -> target.outputStream().use { input.copyTo(it) } }
    Picked(name, target.absolutePath)
} catch (_: Exception) {
    null
}

fun mib(bytes: Long): String = if (bytes >= 1 shl 20) "%.1f MiB".format(bytes / 1048576.0) else "%.0f KiB".format(bytes / 1024.0)

/** "Nộp bài" on a deadline's detail: opens the submit sheet. Only assignments are submitted here. */
@Composable
fun SubmitEntry(d: Deadline, model: LumusModel, primary: Boolean = false) {
    if (d.quiz || d.site == PERSONAL) return
    var open by remember { mutableStateOf(false) }
    LButton(
        "Nộp bài",
        { if (model.sampling) model.notify("Đang xem dữ liệu mẫu, không nộp bài thật.") else open = true },
        Modifier.fillMaxWidth(),
        kind = if (primary) Kind.Primary else Kind.Tint,
    )
    if (open) SubmitSheet(d, model) { open = false }
}

private sealed interface Step {
    data object Compose : Step
    data class Review(val review: SubmitReview, val draft: Boolean, val added: List<Picked>) : Step
    data class Done(val outcome: SubmitOutcome) : Step
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SubmitSheet(d: Deadline, model: LumusModel, dismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var form by remember { mutableStateOf<SubmitForm?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var step by remember { mutableStateOf<Step>(Step.Compose) }
    var text by remember { mutableStateOf("") }
    val picked = remember { mutableStateListOf<Picked>() }
    val removed = remember { mutableStateListOf<String>() }
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    LaunchedEffect(d.site, d.id) {
        try {
            val f = withContext(Dispatchers.IO) { submitInspect(d.site, d.id) }
            text = f.info().text.orEmpty()
            form = f
        } catch (e: LumusException) {
            error = e.message
        }
    }
    DisposableEffect(Unit) { onDispose { cacheRoot(context).deleteRecursively() } }

    val chooser = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        scope.launch {
            busy = true
            val copies = withContext(Dispatchers.IO) {
                uris.mapIndexedNotNull { i, u -> copyPicked(context, u, picked.size + i) }
            }
            copies.forEach { c -> if (picked.none { it.name.equals(c.name, true) }) picked += c }
            busy = false
        }
    }

    fun review(draft: Boolean) {
        val f = form ?: return
        scope.launch {
            busy = true
            error = null
            try {
                val r = withContext(Dispatchers.IO) { f.review(text, picked.map { it.path }, removed.toList(), draft) }
                step = Step.Review(r, draft, picked.toList())
            } catch (e: LumusException) {
                error = e.message
            }
            busy = false
        }
    }

    ModalBottomSheet(
        onDismissRequest = { if (!busy) dismiss() },
        sheetState = state,
        containerColor = MaterialTheme.colorScheme.surface,
    ) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = Gutter).padding(bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text("Nộp bài", style = MaterialTheme.typography.titleLarge)
            Muted(d.title)
            val info = form?.info()
            val outcome = (step as? Step.Done)?.outcome
            if ((info == null && error == null) || busy) {
                LinearProgressIndicator(Modifier.fillMaxWidth())
            }
            when {
                outcome != null -> {
                    Text(outcome.message)
                    LButton("Xong", dismiss, Modifier.fillMaxWidth())
                }
                info == null || info.webUrl != null -> {
                    if (info == null && error == null) Muted("Đang kiểm tra quyền nộp bài trên Courses…")
                    error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                    if (info?.webUrl != null) Muted(
                        if (info.fitnhom) "Bài này chọn làm một mình hoặc theo nhóm và đọc cam kết trên Courses."
                        else "Bài này dùng biểu mẫu chưa hỗ trợ trong Lumus.",
                    )
                    val url = info?.webUrl ?: d.page
                    if (info != null || error != null) {
                        if (url.isNotEmpty()) LButton("Mở trên Courses", { openLink(context, url) }, Modifier.fillMaxWidth(), leading = icon("open"))
                    }
                }
                step is Step.Review -> ReviewStep(
                    info, step as Step.Review, removed, error, busy, { step = Step.Compose; error = null },
                ) { consent ->
                    val s = step as Step.Review
                    scope.launch {
                        busy = true
                        error = null
                        try {
                            val out = withContext(Dispatchers.IO) { s.review.send(consent) }
                            out.status?.let { model.submitStatus(d, it) }
                            step = Step.Done(out)
                        } catch (e: LumusException) {
                            error = e.message
                        }
                        busy = false
                    }
                }
                else -> ComposeStep(
                    info, text, { text = it }, picked, removed, error, busy,
                    pick = { chooser.launch(arrayOf("*/*")) },
                    review = ::review,
                    open = { openLink(context, d.page) },
                    hasPage = d.page.isNotEmpty(),
                )
            }
        }
    }
}

@Composable
private fun ComposeStep(
    info: SubmitInfo, text: String, onText: (String) -> Unit, picked: MutableList<Picked>, removed: MutableList<String>,
    error: String?, busy: Boolean, pick: () -> Unit, review: (Boolean) -> Unit, open: () -> Unit, hasPage: Boolean,
) {
    val limits = buildList {
        add("Tối đa ${info.maxFiles} tệp, tổng 128 MiB")
        if (info.maxBytes > 0uL) add("mỗi tệp ${mib(info.maxBytes.toLong())}")
        if (info.extensions.isNotBlank()) add("loại ${info.extensions}")
        if (info.maxWords > 0uL) add("văn bản tối đa ${info.maxWords} từ")
    }.joinToString(", ")
    if (info.group) Muted("Bài nhóm: thay đổi nội dung ảnh hưởng cả nhóm.")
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
                    TextButton({ if (gone) removed -= name else removed += name }) { Text(if (gone) "Giữ lại" else "Bỏ tệp") }
                }
            }
            picked.toList().forEachIndexed { i, p ->
                if (i > 0 || info.files.isNotEmpty()) Hairline(start = Gutter)
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Gutter, end = 4.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("${p.name} (mới)", Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis)
                    TextButton({ picked -= p }) { Text("Bỏ") }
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
private fun ReviewStep(
    info: SubmitInfo, s: Step.Review, removed: List<String>, error: String?, busy: Boolean,
    back: () -> Unit, send: (SubmitConsent) -> Unit,
) {
    val overwrites = s.review.overwrites()
    val sizes = s.review.sizes()
    var sure by remember { mutableStateOf(false) }
    var overwrite by remember { mutableStateOf(false) }
    var group by remember { mutableStateOf(false) }
    var statement by remember { mutableStateOf(false) }
    Text(if (s.draft) "Xem lại trước khi lưu nháp" else "Xem lại trước khi nộp", style = MaterialTheme.typography.titleMedium)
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
