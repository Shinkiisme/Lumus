package io.lumus.android

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Card
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uniffi.lumus_core.AlertMode
import uniffi.lumus_core.AlertSettings
import uniffi.lumus_core.NewsReminder
import uniffi.lumus_core.PersonalTask
import uniffi.lumus_core.maskDate
import uniffi.lumus_core.newsTopics
import uniffi.lumus_core.syncChoices

// Keep separators out of the editable buffer so backspace always removes one digit.
internal fun String.digits() = filter { it in '0'..'9' }

internal fun TextFieldValue.digitsOnly(limit: Int): TextFieldValue {
    val raw = text.digits().take(limit)
    if (raw == text) return this
    fun position(i: Int) = text.take(i).digits().length.coerceAtMost(limit)
    return TextFieldValue(raw, TextRange(position(selection.start), position(selection.end)))
}

internal fun dateMask(format: (String) -> String) = VisualTransformation { raw ->
    val display = format(raw.text)
    val positions = display.indices.filter { display[it] in '0'..'9' }
    TransformedText(AnnotatedString(display), object : OffsetMapping {
        override fun originalToTransformed(offset: Int) = positions.getOrNull(offset) ?: display.length
        override fun transformedToOriginal(offset: Int) = positions.count { it < offset }
    })
}

/** Adds or edits a personal task; from a school news post it offers the dates the post names. */
@Composable
fun TaskScreen(start: PersonalTask, reminder: NewsReminder?, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var task by remember(start) { mutableStateOf(start) }
    // The deadline is typed as a date and a time, kept apart until saving like the desktop's form.
    var time by remember(start) { mutableStateOf(TextFieldValue(start.due.substringBefore(' ', "").takeIf { ':' in it }.orEmpty().digits())) }
    var date by remember(start) { mutableStateOf(TextFieldValue(start.due.substringAfter(' ').takeIf { '/' in it }.orEmpty().digits())) }
    var deleting by remember(start) { mutableStateOf(false) }
    var touched by remember(start) { mutableStateOf(false) }
    val scan = ui.scan?.takeIf { reminder != null && it.link == reminder.link }
    val hints = reminder?.hints.orEmpty() + scan?.hints.orEmpty()
    // Attachments that name a single open date fill it in, unless the student already typed one.
    LaunchedEffect(scan?.hints) {
        val only = scan?.hints?.filter { !it.expired }?.singleOrNull()
        if (only != null && !touched) {
            date = TextFieldValue(only.date.digits())
            time = TextFieldValue(only.time.digits())
        }
    }
    Column(modifier.padding(horizontal = 16.dp)) {
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(top = 16.dp, bottom = 12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (reminder != null) {
                scan?.progress?.let { Muted(it) }
                scan?.notice?.let { Muted(it) }
                if (hints.isEmpty() && scan?.progress == null && scan?.notice == null) Muted("Tin và tệp đính kèm không ghi rõ hạn. Nhập hạn theo bài gốc.")
                var showExpired by remember(start) { mutableStateOf(false) }
                val expired = hints.count { it.expired }
                if (expired > 0) {
                    LButton(if (showExpired) "Ẩn mốc đã qua" else "Xem $expired mốc đã qua", { showExpired = !showExpired }, kind = Kind.Quiet)
                }
                for (h in hints.filter { !it.expired || showExpired }) {
                    Card(
                        Modifier.fillMaxWidth().clickable(enabled = !h.expired) {
                            touched = true
                            date = TextFieldValue(h.date.digits())
                            time = TextFieldValue(h.time.digits())
                        },
                    ) {
                        Column(Modifier.padding(12.dp)) {
                            Text(
                                listOf(h.time, h.date).filter { it.isNotEmpty() }.joinToString(" ") + if (h.expired) " (đã qua)" else "",
                                fontWeight = FontWeight.SemiBold,
                                color = if (h.expired) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                            )
                            Muted(h.quote)
                            h.source?.let { name ->
                                val link = h.sourceLink
                                if (link == null) Muted(name, small = true)
                                else TextButton(onClick = { openLink(context, link) }) { Text(name) }
                            }
                        }
                    }
                }
            }
            OutlinedTextField(task.title, { task = task.copy(title = it) }, Modifier.fillMaxWidth(), label = { Text("Tên việc") })
            OutlinedTextField(task.course, { task = task.copy(course = it) }, Modifier.fillMaxWidth(), label = { Text("Môn học (không bắt buộc)") })
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    date,
                    { touched = true; date = it.digitsOnly(8) },
                    Modifier.weight(3f),
                    visualTransformation = remember { dateMask { maskDate("", it, true) } },
                    label = { Text("Ngày") },
                    placeholder = { Text("dd/mm/yyyy") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    singleLine = true,
                )
                OutlinedTextField(
                    time,
                    { touched = true; time = it.digitsOnly(4) },
                    Modifier.weight(2f),
                    visualTransformation = remember { dateMask { maskDate("", it, false) } },
                    label = { Text("Giờ") },
                    placeholder = { Text("hh:mm") },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    singleLine = true,
                )
            }
            OutlinedTextField(task.note, { task = task.copy(note = it) }, Modifier.fillMaxWidth(), label = { Text("Ghi chú") }, minLines = 3)
            if (task.id != 0uL) {
                Row(
                    Modifier.fillMaxWidth().toggleable(task.done, role = Role.Checkbox) { task = task.copy(done = it) }
                        .heightIn(min = 48.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(task.done, null)
                    Text("Đã xong", Modifier.padding(start = 10.dp))
                }
                LButton(
                    if (deleting) "Bấm lần nữa để xoá" else "Xoá việc",
                    { if (deleting) model.deleteTask(task.id) else deleting = true },
                    Modifier.fillMaxWidth(), Kind.Danger,
                )
            }
        }
        LButton("Lưu", {
            when {
                date.text.isEmpty() -> model.notify("Chọn hoặc nhập ngày đến hạn.")
                time.text.isEmpty() -> model.notify("Nhập giờ đến hạn theo dạng hh:mm.")
                else -> scope.launch {
                    val due = maskDate("", time.text, false) + " " + maskDate("", date.text, true)
                    model.saveTask(task.copy(due = due))
                }
            }
        }, Modifier.fillMaxWidth().padding(bottom = 8.dp))
    }
}

private val taskHours = listOf(72L to "3 ngày", 24L to "24 giờ", 6L to "6 giờ", 1L to "1 giờ")
private val examHours = listOf(168L to "7 ngày", 72L to "3 ngày", 24L to "24 giờ", 2L to "2 giờ")

/** The desktop's notification settings: sources, reminders ahead, quiet hours and refresh interval. */
@Composable
fun AlertsScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val s = ui.alerts ?: return
    fun has(flag: String) = flag in s.flags
    fun save(next: AlertSettings) = model.saveAlerts(next)
    fun toggle(flag: String) = save(s.copy(flags = if (has(flag)) s.flags - flag else s.flags + flag))
    fun hour(exam: Boolean, h: Long) {
        val list = if (exam) s.examHours else s.taskHours
        val next = if (h in list) list - h else list + h
        save(if (exam) s.copy(examHours = next) else s.copy(taskHours = next))
    }

    @Composable
    fun Switched(flag: String, title: String, sub: String? = null, heading: Boolean = false) {
        Row(
            Modifier.fillMaxWidth().toggleable(has(flag), role = Role.Switch) { toggle(flag) }
                .heightIn(min = 48.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(title, style = if (heading) MaterialTheme.typography.titleMedium else MaterialTheme.typography.bodyLarge)
                sub?.let { Muted(it) }
            }
            Switch(checked = has(flag), onCheckedChange = null)
        }
    }

    @Composable
    fun Hours(exam: Boolean) {
        val list = if (exam) s.examHours else s.taskHours
        Muted("Nhắc trước", small = true)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for ((h, label) in if (exam) examHours else taskHours) {
                FilterChip(selected = h in list, onClick = { hour(exam, h) }, label = { Text(label) })
            }
        }
    }

    Column(modifier.verticalScroll(rememberScrollState()).padding(pagePadding())) {
        Switched("Enabled", "Nhận thông báo")
        if (!has("Enabled")) {
            Muted("Đã tắt thông báo. Các lựa chọn của bạn vẫn được lưu.")
            return@Column
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { model.preset(AlertMode.MINIMAL) }) { Text("Tối giản") }
            OutlinedButton(onClick = { model.preset(AlertMode.BALANCED) }) { Text("Cân bằng") }
            OutlinedButton(onClick = { model.preset(AlertMode.FULL) }) { Text("Đầy đủ") }
        }
        Hairline(Modifier.padding(vertical = 8.dp))
        Switched("Deadline", "Deadline", heading = true)
        if (has("Deadline")) {
            Switched("NewTask", "Bài tập mới")
            Switched("ChangedTask", "Thay đổi hạn nộp")
            Switched("DueTask", "Sắp đến hạn")
            if (has("DueTask")) Hours(false)
        }
        Hairline(Modifier.padding(vertical = 8.dp))
        Switched("Exams", "Lịch thi", heading = true)
        if (has("Exams")) {
            Switched("NewExam", "Có lịch thi mới")
            Switched("ChangedExam", "Đổi ngày, giờ hoặc phòng thi")
            Switched("DueExam", "Sắp đến giờ thi")
            if (has("DueExam")) Hours(true)
        }
        Hairline(Modifier.padding(vertical = 8.dp))
        Switched("News", "Tin trường", heading = true)
        if (has("News")) {
            Switched("AllStudents", "Cả tin ngoài hồ sơ học tập")
            for (t in remember { newsTopics() }) Switched(t.flag, t.name)
            OutlinedTextField(
                s.keywords,
                { save(s.copy(keywords = it)) },
                Modifier.fillMaxWidth(),
                label = { Text("Từ khoá ưu tiên") },
                supportingText = { Text("Luôn báo tin có từ khoá. Ngăn cách bằng dấu phẩy.") },
                placeholder = { Text("Học bổng, TOEIC, đăng ký học phần") },
            )
        }
        Switched("Lessons", "Thay đổi lịch", heading = true)
        if (has("Lessons")) {
            Switched("LessonsAuto", "Tự áp dụng lịch học và lịch thi rõ ràng")
            Switched("Moves", "Theo dõi gia hạn từ tin trường")
            if (movesEnabled(s.flags)) Switched("MovesAuto", "Tự áp dụng gia hạn rõ ràng")
        }
        Switched("Forum", "Diễn đàn môn học")
        Hairline(Modifier.padding(vertical = 8.dp))
        Switched("Quiet", "Giờ yên lặng", heading = true)
        if (has("Quiet")) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.Center) {
                Muted("Từ", Modifier.padding(top = 14.dp))
                HourPicker(s.quietStart) { save(s.copy(quietStart = it)) }
                Muted("đến", Modifier.padding(top = 14.dp))
                HourPicker(s.quietEnd) { save(s.copy(quietEnd = it)) }
            }
            Switched("Urgent", "Vẫn báo hạn nộp còn ≤ 1 giờ và ca thi còn ≤ 2 giờ")
        }
        SectionHeader("Tự cập nhật")
        Muted("Chế độ tiết kiệm pin có thể làm chậm cập nhật.")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (m in remember { syncChoices() }) {
                FilterChip(selected = s.syncMinutes == m, onClick = { save(s.copy(syncMinutes = m)) }, label = { Text("$m phút") })
            }
        }
    }
}

@Composable
private fun HourPicker(value: UInt, onPick: (UInt) -> Unit) {
    var open by remember { mutableStateOf(false) }
    androidx.compose.foundation.layout.Box {
        OutlinedButton(onClick = { open = true }) { Text("%02d:00".format(value.toInt())) }
        androidx.compose.material3.DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for (h in 0u until 24u) {
                androidx.compose.material3.DropdownMenuItem(
                    text = { Text("%02d:00".format(h.toInt())) },
                    onClick = { open = false; onPick(h) },
                )
            }
        }
    }
}

fun movesEnabled(flags: List<String>) = "Lessons" in flags && "Moves" in flags
