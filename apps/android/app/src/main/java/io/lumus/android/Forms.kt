package io.lumus.android

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uniffi.lumus_core.AlertMode
import uniffi.lumus_core.AlertSettings
import uniffi.lumus_core.NewsReminder
import uniffi.lumus_core.PersonalTask
import uniffi.lumus_core.maskDate
import uniffi.lumus_core.newsTopics
import uniffi.lumus_core.syncChoices

/** Adds or edits a personal task; from a school news post it offers the dates the post names. */
@Composable
fun TaskScreen(start: PersonalTask, reminder: NewsReminder?, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    var task by remember(start) { mutableStateOf(start) }
    // The deadline is typed as a date and a time, kept apart until saving like the desktop's form.
    var time by remember(start) { mutableStateOf(start.due.substringBefore(' ', "").takeIf { ':' in it }.orEmpty()) }
    var date by remember(start) { mutableStateOf(start.due.substringAfter(' ').takeIf { '/' in it }.orEmpty()) }
    var deleting by remember(start) { mutableStateOf(false) }
    var touched by remember(start) { mutableStateOf(false) }
    val scan = ui.scan?.takeIf { reminder != null && it.link == reminder.link }
    val hints = reminder?.hints.orEmpty() + scan?.hints.orEmpty()
    // Attachments that name a single open date fill it in, unless the student already typed one.
    LaunchedEffect(scan?.hints) {
        val only = scan?.hints?.filter { !it.expired }?.singleOrNull()
        if (only != null && !touched) {
            date = only.date
            time = only.time
        }
    }
    Column(modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (reminder != null) {
            Text("Từ tin trường", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
            scan?.progress?.let { Muted(it) }
            scan?.notice?.let { Muted(it) }
            if (hints.isEmpty() && scan?.progress == null) Muted("Tin và tệp đính kèm không ghi rõ hạn. Nhập hạn theo bài gốc.")
            for (h in hints) {
                Card(
                    Modifier.fillMaxWidth().clickable(enabled = !h.expired) {
                        touched = true
                        date = h.date
                        time = h.time
                    },
                ) {
                    Column(Modifier.padding(12.dp)) {
                        Text(
                            listOf(h.time, h.date).filter { it.isNotEmpty() }.joinToString(" ") + if (h.expired) " · đã qua" else "",
                            fontWeight = FontWeight.SemiBold,
                            color = if (h.expired) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                        )
                        Muted(h.quote)
                        h.source?.let { name ->
                            TextButton(onClick = { h.sourceLink?.let { openLink(context, it) } }) { Text(name) }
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
                { touched = true; date = maskDate(date, it, true) },
                Modifier.weight(3f),
                label = { Text("Ngày") },
                placeholder = { Text("dd/mm/yyyy") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                singleLine = true,
            )
            OutlinedTextField(
                time,
                { touched = true; time = maskDate(time, it, false) },
                Modifier.weight(2f),
                label = { Text("Giờ") },
                placeholder = { Text("hh:mm") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                singleLine = true,
            )
        }
        OutlinedTextField(task.note, { task = task.copy(note = it) }, Modifier.fillMaxWidth(), label = { Text("Ghi chú") }, minLines = 3)
        if (task.id != 0uL) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(task.done, { task = task.copy(done = it) })
                Text("Đã xong")
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = {
                when {
                    date.isEmpty() -> model.notify("Chọn hoặc nhập ngày đến hạn.")
                    time.isEmpty() -> model.notify("Nhập giờ đến hạn theo dạng hh:mm.")
                    else -> scope.launch { model.saveTask(task.copy(due = "$time $date")) }
                }
            }) { Text("Lưu") }
            OutlinedButton(onClick = { model.goBack() }) { Text("Huỷ") }
            if (task.id != 0uL) {
                TextButton(onClick = { if (deleting) model.deleteTask(task.id) else deleting = true }) {
                    Text(if (deleting) "Bấm lần nữa để xoá" else "Xoá", color = MaterialTheme.colorScheme.error)
                }
            }
        }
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
    fun Switched(flag: String, title: String, sub: String? = null) {
        Row(Modifier.fillMaxWidth().clickable { toggle(flag) }.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(title)
                sub?.let { Muted(it) }
            }
            Switch(checked = has(flag), onCheckedChange = { toggle(flag) })
        }
    }

    @Composable
    fun Hours(exam: Boolean) {
        val list = if (exam) s.examHours else s.taskHours
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.Center) {
            Muted("Nhắc trước", Modifier.padding(top = 14.dp))
            for ((h, label) in if (exam) examHours else taskHours) {
                FilterChip(selected = h in list, onClick = { hour(exam, h) }, label = { Text(label) })
            }
        }
    }

    Column(modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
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
        SectionTitle("Deadline")
        Switched("Deadline", "Nhận thông báo deadline")
        if (has("Deadline")) {
            Switched("NewTask", "Bài tập mới")
            Switched("ChangedTask", "Thay đổi hạn nộp")
            Switched("DueTask", "Sắp đến hạn")
            if (has("DueTask")) Hours(false)
        }
        SectionTitle("Lịch thi")
        Switched("Exams", "Nhận thông báo lịch thi")
        if (has("Exams")) {
            Switched("NewExam", "Có lịch thi mới")
            Switched("ChangedExam", "Đổi ngày, giờ hoặc phòng thi")
            Switched("DueExam", "Sắp đến giờ thi")
            if (has("DueExam")) Hours(true)
        }
        SectionTitle("Tin trường")
        Switched("News", "Nhận tin trường")
        if (has("News")) {
            Switched("AllStudents", "Mọi tin, kể cả tin không dành cho bạn")
            for (t in remember { newsTopics() }) Switched(t.flag, t.name)
            OutlinedTextField(
                s.keywords,
                { save(s.copy(keywords = it)) },
                Modifier.fillMaxWidth(),
                label = { Text("Từ khoá ưu tiên ngoài bộ lọc, ngăn cách bằng dấu phẩy") },
                placeholder = { Text("Học bổng, TOEIC, đăng ký học phần") },
            )
        }
        Switched("Forum", "Diễn đàn môn học")
        SectionTitle("Giờ yên lặng")
        Switched("Quiet", "Không báo trong giờ yên lặng", "%02d:00 – %02d:00".format(s.quietStart.toInt(), s.quietEnd.toInt()))
        if (has("Quiet")) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Muted("Từ")
                HourPicker(s.quietStart) { save(s.copy(quietStart = it)) }
                Muted("đến")
                HourPicker(s.quietEnd) { save(s.copy(quietEnd = it)) }
            }
            Switched("Urgent", "Vẫn báo hạn nộp còn ≤ 1 giờ và ca thi còn ≤ 2 giờ")
        }
        SectionTitle("Tự cập nhật")
        Muted("Android chạy việc nền ít nhất 15 phút một lần, và có thể thưa hơn khi máy tiết kiệm pin.")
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
