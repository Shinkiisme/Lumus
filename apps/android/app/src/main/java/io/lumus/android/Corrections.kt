package io.lumus.android

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewModelScope
import java.net.URI
import java.util.UUID
import kotlinx.coroutines.launch
import uniffi.lumus_core.AiPlace
import uniffi.lumus_core.ChangeInfo
import uniffi.lumus_core.DeadlineHint
import uniffi.lumus_core.NoticeGroup
import uniffi.lumus_core.PersonalTask
import uniffi.lumus_core.aiQuestion
import uniffi.lumus_core.aiReasons
import uniffi.lumus_core.aiReport

// Only public news feeds, never an arbitrary host below the university domain.
private val publicSites = setOf("hcmus", "ctsv", "ktdbcl", "fit", "ctda", "math", "phys", "chemistry",
    "environment", "fbb", "fetel", "fis", "geology", "mst", "oceanology")

internal fun publicPost(link: String): String {
    val uri = runCatching { URI(link) }.getOrNull() ?: return ""
    val host = uri.host?.lowercase()?.removePrefix("www.") ?: return ""
    val site = if (host == "hcmus.edu.vn") "hcmus" else host.removeSuffix(".hcmus.edu.vn")
    if (uri.scheme != "https" || !host.endsWith("hcmus.edu.vn") || site !in publicSites ||
        uri.userInfo != null || uri.port != -1 || uri.query != null || uri.fragment != null ||
        uri.path.length < 2 || uri.path.contains("%") || uri.path.contains("..") || uri.path.contains(Regex("(?i)(token|login|auth|portal|course|classroom|participant|password|session|@|[?&=])"))) return ""
    return uri.toASCIIString()
}

// Typed notes and copied snippets can contain credentials even without a URL.
private val credential = Regex("""(?i)\b(?:bearer\s+|(?:[a-z_]*token|password|passport|sessionid|api[_-]?key)\s*[:=]\s*)\S+""")
internal fun reportText(text: String) = credential.replace(text, "…")

data class Correction(val place: AiPlace, val item: String, val content: String, val how: String = "", val link: String = "")

internal fun ChangeInfo.correction() = Correction(AiPlace.SCHEDULE, id, "$summary\n$quote",
    if (applied) "tự thêm" else "đề xuất", link)

internal fun NoticeGroup.correction(grouped: Boolean = false) = Correction(
    if (grouped) AiPlace.GROUP else AiPlace.DEADLINE, group,
    if (grouped) members.joinToString("\n") { it.body } else "${head.body}\n$due\n$quote",
    if (grouped) "" else "đề xuất",
    head.link.takeIf { head.kind == "Tin trường" }.orEmpty(),
)

internal fun DeadlineHint.correction(task: PersonalTask): Correction {
    // Attachment text stays on this device.
    val excerpt = quote.takeIf { source == null && sourceLink == null }.orEmpty()
    return Correction(AiPlace.DEADLINE, "${task.source}:$date:$time", "${task.title}\n$date $time\n$excerpt", "đề xuất", task.source)
}

internal fun PersonalTask.correction(ui: UiState): Correction? {
    if (id == 0uL) return (ui.screen as? Screen.Task)?.takeIf { it.task == this }?.suggestion
    ui.taskSuggestions[id]?.let { return it }
    if (source.isBlank()) return null
    return ui.inbox.groups.values.firstOrNull { group ->
        group.quote.isNotBlank() && (group.head.link == source || group.sources.any { it.url == source })
    }?.correction() ?: Correction(AiPlace.DEADLINE, "task:$id", "$title\n$due", "đề xuất", source)
}

internal class ReportDraft {
    var preview: Int? = null
    var code by mutableStateOf("")
    var note by mutableStateOf("")
    var attach by mutableStateOf(false)
    var sending by mutableStateOf(false)
    var sent by mutableStateOf(false)
    var failed by mutableStateOf(false)

    fun body(item: Correction, format: (AiPlace, String, String, String, String, String) -> String? = ::aiReport): String? {
        if (code.isEmpty() || code == "other" && note.isBlank()) return null
        return format(item.place, code, item.how, publicPost(item.link), if (code == "other") reportText(note) else "",
            if (attach) reportText(item.content) else "")?.take(MAX_NOTE)
    }

    suspend fun send(text: String, sample: Boolean, version: String,
        sender: suspend (FeedbackKind, String, String, String) -> Boolean = ::sendFeedback) {
        if (sent || sending || text.isBlank()) return
        sending = true
        try {
            sent = !sample && sender(FeedbackKind.Bug, text, "", version)
            failed = !sent
            if (sent) {
                note = ""
                attach = false
            }
        } finally {
            sending = false
        }
    }
}

internal val LocalSample = staticCompositionLocalOf { true }
internal val LocalReportModel = staticCompositionLocalOf<LumusModel?> { null }

@Composable
internal fun InlineReport(item: Correction, modifier: Modifier = Modifier, label: String = "Chưa đúng", opened: Boolean = false, muted: Boolean = false) {
    val model = LocalReportModel.current ?: return
    val sample = LocalSample.current
    val key = remember(item.item, item.place, sample) { "$sample:${item.place}:${UUID.nameUUIDFromBytes(item.item.toByteArray())}" }
    var open by rememberSaveable(key) { mutableStateOf(opened) }
    // Successful reports stay quiet for the session, even when a row leaves the list.
    val draft = remember(key) { model.reports.getOrPut(key) { ReportDraft() } }
    LaunchedEffect(item.content) {
        if (draft.preview != item.content.hashCode()) draft.attach = false
        draft.preview = item.content.hashCode()
    }
    Column(modifier) {
        if (draft.sent) {
            Muted("Đã gửi. Cảm ơn bạn!")
        } else if (!open) {
            LButton(label, { open = true }, Modifier.rowBleed(TextPad), kind = if (muted) Kind.Muted else Kind.Quiet)
        } else {
            val version = (LocalContext.current.applicationContext as LumusApp).updates.current
            Text(remember(item.place) { aiQuestion(item.place) })
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (reason in remember(item.place) { aiReasons(item.place) }) {
                    Pill(reason.label, { draft.code = reason.code; draft.failed = false },
                        primary = draft.code == reason.code, height = 34.dp, enabled = !draft.sending)
                }
            }
            if (draft.code.isNotEmpty()) {
                if (draft.code == "other") LumusTextField(draft.note, { draft.note = it.take(300) },
                    Modifier.fillMaxWidth(), label = "Điều chưa đúng", singleLine = true)
                Row(Modifier.fillMaxWidth().rowBleed().toggleable(draft.attach, enabled = !draft.sending, role = Role.Checkbox) { draft.attach = it }
                    .heightIn(min = 48.dp).padding(horizontal = RowPad), verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(draft.attach, null)
                    Text("Gửi kèm nội dung này", Modifier.padding(start = 10.dp))
                }
                val text = remember(item, draft.code, draft.note, draft.attach) { draft.body(item) }
                if (draft.attach && text != null) Muted("Lỗi\n$text\nandroid $version\n${androidSystem()}")
                if (draft.failed) Text("Chưa gửi được.", color = lumus.warn)
                if (sample) Muted("Dữ liệu mẫu, không gửi góp ý.")
                FlowRow {
                    Pill(if (draft.failed) "Thử lại" else "Gửi", {
                        if (text != null) model.viewModelScope.launch { draft.send(text, sample || model.sampling, version) }
                    }, primary = true, height = 40.dp, enabled = !sample && text != null && !draft.sending)
                    LButton("Thôi", {
                        draft.code = ""
                        draft.note = ""
                        draft.attach = false
                        draft.failed = false
                        open = false
                    }, kind = Kind.Quiet, enabled = !draft.sending)
                }
            }
        }
    }
}

internal fun uniffi.lumus_core.NoticeInfo.missed() = Correction(
    AiPlace.MISSED, noticeKey(this), "$body\n$content", link = link.takeIf { kind == "Tin trường" }.orEmpty(),
)

@Composable
internal fun AfterCorrection(item: Correction, model: LumusModel) {
    Column(Modifier.padding(horizontal = Edge)) {
        Muted(item.content.substringBefore('\n'), maxLines = 2)
        InlineReport(item)
        LButton("Đóng", { model.offerCorrection(null) }, kind = Kind.Quiet)
    }
}
