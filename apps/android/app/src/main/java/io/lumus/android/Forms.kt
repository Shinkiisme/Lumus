package io.lumus.android

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.time.format.ResolverStyle
import kotlinx.coroutines.launch
import uniffi.lumus_core.AlertMode
import uniffi.lumus_core.AlertSettings
import uniffi.lumus_core.NewsReminder
import uniffi.lumus_core.PersonalTask
import uniffi.lumus_core.maskDate
import uniffi.lumus_core.newsTopics
import uniffi.lumus_core.syncChoices

private val strictDate = DateTimeFormatter.ofPattern("dd/MM/uuuu").withResolverStyle(ResolverStyle.STRICT)
private val strictTime = DateTimeFormatter.ofPattern("HH:mm").withResolverStyle(ResolverStyle.STRICT)

internal data class TaskValidation(
    val titleError: String? = null,
    val dateError: String? = null,
    val timeError: String? = null,
) {
    val valid: Boolean get() = titleError == null && dateError == null && timeError == null
}

internal fun validateTask(title: String, dateDigits: String, timeDigits: String): TaskValidation {
    val titleErr = if (title.isBlank()) "Nhập tên việc." else null
    val dateOk = dateDigits.length == 8 && runCatching {
        val d = "${dateDigits.substring(0, 2)}/${dateDigits.substring(2, 4)}/${dateDigits.substring(4, 8)}"
        LocalDate.parse(d, strictDate)
    }.isSuccess
    val timeOk = timeDigits.length == 4 && runCatching {
        val t = "${timeDigits.substring(0, 2)}:${timeDigits.substring(2, 4)}"
        LocalTime.parse(t, strictTime)
    }.isSuccess
    return TaskValidation(
        titleError = titleErr,
        dateError = if (!dateOk) "Nhập ngày hợp lệ (dd/mm/yyyy)." else null,
        timeError = if (!timeOk) "Nhập giờ hợp lệ (hh:mm)." else null,
    )
}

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
    var confirmDelete by remember(start) { mutableStateOf(false) }
    var saving by remember(start) { mutableStateOf(false) }
    var touched by remember(start) { mutableStateOf(false) }
    var titleError by remember(start) { mutableStateOf<String?>(null) }
    var dateError by remember(start) { mutableStateOf<String?>(null) }
    var timeError by remember(start) { mutableStateOf<String?>(null) }
    val scan = ui.scan?.takeIf { reminder != null && it.link == reminder.link }
    val hints = reminder?.hints.orEmpty() + scan?.hints.orEmpty()
    // Attachments that name a single open date fill it in, unless the student already typed one.
    LaunchedEffect(scan?.hints) {
        val only = scan?.hints?.filter { !it.expired }?.singleOrNull()
        if (only != null && !touched) {
            date = TextFieldValue(only.date.digits())
            time = TextFieldValue(only.time.digits())
            dateError = null
            timeError = null
        }
    }
    if (confirmDelete) AlertDialog(
        onDismissRequest = { confirmDelete = false },
        containerColor = MaterialTheme.colorScheme.surface,
        title = { Text("Xoá việc cá nhân?") },
        text = { Text("Xoá \"${task.title.ifBlank { "việc này" }}\" khỏi máy? Không thể hoàn tác.") },
        confirmButton = {
            TextButton({ confirmDelete = false; model.deleteTask(task.id) }) {
                Text("Xoá", color = MaterialTheme.colorScheme.error)
            }
        },
        dismissButton = { TextButton({ confirmDelete = false }) { Text("Huỷ") } },
    )
    Column(modifier) {
        FadingColumn(
            Modifier.weight(1f),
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
                    Group(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(RowPad)).clickable(enabled = !h.expired) {
                            touched = true
                            date = TextFieldValue(h.date.digits())
                            time = TextFieldValue(h.time.digits())
                            dateError = null
                            timeError = null
                        },
                    ) {
                        Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(
                                listOf(h.time, h.date).filter { it.isNotEmpty() }.joinToString(" ") + if (h.expired) " (đã qua)" else "",
                                fontWeight = FontWeight.SemiBold,
                                color = if (h.expired) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                            )
                            Muted(h.quote)
                            InlineReport(h.correction(start))
                            h.source?.let { name ->
                                val link = h.sourceLink
                                if (link == null) Muted(name, small = true)
                                else TextButton(onClick = { openLink(context, link) }) { Text(name) }
                            }
                        }
                    }
                }
            }
            LumusTextField(
                task.title,
                { task = task.copy(title = it); titleError = null },
                Modifier.fillMaxWidth(),
                label = "Tên việc",
                placeholder = "Nhập tên việc",
                isError = titleError != null,
                supportingText = titleError,
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
            )
            LumusTextField(
                task.course,
                { task = task.copy(course = it) },
                Modifier.fillMaxWidth(),
                label = "Môn học (không bắt buộc)",
                placeholder = "Ví dụ: Cơ sở dữ liệu",
                singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LumusTextField(
                    date,
                    { touched = true; date = it.digitsOnly(8); dateError = null },
                    Modifier.weight(3f),
                    visualTransformation = remember { dateMask { maskDate("", it, true) } },
                    label = "Ngày",
                    placeholder = "dd/mm/yyyy",
                    isError = dateError != null,
                    supportingText = dateError,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Next),
                    singleLine = true,
                )
                LumusTextField(
                    time,
                    { touched = true; time = it.digitsOnly(4); timeError = null },
                    Modifier.weight(2f),
                    visualTransformation = remember { dateMask { maskDate("", it, false) } },
                    label = "Giờ",
                    placeholder = "hh:mm",
                    isError = timeError != null,
                    supportingText = timeError,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Next),
                    singleLine = true,
                )
            }
            LumusTextField(
                task.note,
                { task = task.copy(note = it) },
                Modifier.fillMaxWidth(),
                label = "Ghi chú",
                placeholder = "Thêm ghi chú",
                minLines = 3,
            )
            if (reminder == null) start.correction(ui)?.let { report ->
                report.content.substringAfterLast('\n').takeIf { it.isNotBlank() && it != task.note && it != task.due }?.let { Muted(it) }
                InlineReport(report)
            }
            if (task.id != 0uL) {
                Group {
                    Row(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(RowPad)).toggleable(task.done, role = Role.Checkbox) { task = task.copy(done = it) }
                            .heightIn(min = 56.dp).padding(horizontal = Gutter),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(task.done, null)
                        Text("Đã xong", Modifier.padding(start = 10.dp))
                    }
                    Hairline(start = Gutter)
                    GroupRow(
                        "Xoá việc",
                        onClick = { confirmDelete = true },
                        leading = { Icon(icon("trash"), null, tint = MaterialTheme.colorScheme.error) },
                        titleColor = MaterialTheme.colorScheme.error,
                    )
                }
            }
        }
        Hairline()
        LButton(
            "Lưu",
            {
                val check = validateTask(task.title, date.text, time.text)
                titleError = check.titleError
                dateError = check.dateError
                timeError = check.timeError
                if (check.valid && !saving) {
                    saving = true
                    scope.launch {
                        val due = maskDate("", time.text, false) + " " + maskDate("", date.text, true)
                        val suggestion = if (reminder == null) start.correction(ui) else hints.firstOrNull {
                            !it.expired && it.date.digits() == date.text && it.time.digits() == time.text
                        }?.correction(start)
                        if (!model.saveTask(task.copy(due = due), suggestion)) saving = false
                    }
                }
            },
            Modifier.fillMaxWidth().padding(horizontal = Gutter, vertical = 12.dp),
            enabled = !saving,
        )
    }
}

private val taskHours = listOf(72L to "3 ngày", 24L to "24 giờ", 6L to "6 giờ", 1L to "1 giờ")
private val examHours = listOf(168L to "7 ngày", 72L to "3 ngày", 24L to "24 giờ", 2L to "2 giờ")

/** The desktop's notification settings: sources, reminders ahead, quiet hours and refresh interval. */
@Composable
fun AlertsScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    var custom by rememberSaveable { mutableStateOf(false) }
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
            Modifier.fillMaxWidth().padding(horizontal = Gutter - RowPad).clip(RoundedCornerShape(RowPad))
                .toggleable(has(flag), role = Role.Switch) { toggle(flag) }
                .heightIn(min = 52.dp).padding(horizontal = RowPad, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(title, style = if (heading) MaterialTheme.typography.titleMedium else MaterialTheme.typography.bodyLarge)
                sub?.let { Muted(it) }
            }
            Spacer(Modifier.width(12.dp))
            Switch(checked = has(flag), onCheckedChange = null)
        }
    }

    @Composable
    fun Hours(exam: Boolean) {
        val list = if (exam) s.examHours else s.taskHours
        Column(Modifier.padding(horizontal = Gutter, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Muted("Nhắc trước", small = true)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((h, label) in if (exam) examHours else taskHours) {
                    val selected = h in list
                    FilterChip(
                        selected = selected,
                        onClick = { hour(exam, h) },
                        label = { Text(label) },
                        colors = lumusFilterChipColors(),
                        border = lumusFilterChipBorder(selected),
                    )
                }
            }
        }
    }

    FadingColumn(modifier) {
        Group {
            Switched(
                "Enabled",
                "Nhận thông báo",
                sub = if (!has("Enabled")) "Đã tắt thông báo. Các lựa chọn của bạn vẫn được lưu." else null,
            )
        }
        if (!has("Enabled")) return@FadingColumn
        BlockedNotificationsWarning(ui)
        val mode = alertModeOf(s)
        SectionHeader("Chế độ nhắc")
        Group {
            // 4dp here plus the row's own 12dp lines the names up with the rows around them.
            Column(Modifier.padding(4.dp)) {
                AlertMode.entries.forEach { ChoiceRow(it.label, mode == it, note = it.covers) { model.preset(it) } }
            }
            Hairline(start = Gutter)
            GroupRow(
                "Tuỳ chỉnh", if (mode == null) "Đang dùng lựa chọn riêng của bạn" else "Chọn từng loại thông báo",
                onClick = { custom = !custom },
            ) { Icon(icon(if (custom) "down" else "right"), if (custom) "Thu gọn" else "Mở rộng") }
        }
        if (custom) {
            Group(Modifier.padding(top = 12.dp)) {
                Switched("Deadline", "Deadline", heading = true)
                if (has("Deadline")) {
                    Hairline()
                    Switched("NewTask", "Bài tập mới")
                    Hairline(start = Gutter)
                    Switched("ChangedTask", "Thay đổi hạn nộp")
                    Hairline(start = Gutter)
                    Switched("DueTask", "Sắp đến hạn")
                    if (has("DueTask")) {
                        Hairline(start = Gutter)
                        Hours(false)
                    }
                }
            }
            Group(Modifier.padding(top = 12.dp)) {
                Switched("Exams", "Lịch thi", heading = true)
                if (has("Exams")) {
                    Hairline()
                    Switched("NewExam", "Có lịch thi mới")
                    Hairline(start = Gutter)
                    Switched("ChangedExam", "Đổi ngày, giờ hoặc phòng thi")
                    Hairline(start = Gutter)
                    Switched("DueExam", "Sắp đến giờ thi")
                    if (has("DueExam")) {
                        Hairline(start = Gutter)
                        Hours(true)
                    }
                }
            }
            Group(Modifier.padding(top = 12.dp)) {
                Switched("News", "Tin trường", heading = true)
                if (has("News")) {
                    Hairline()
                    Switched("AllStudents", "Cả tin ngoài hồ sơ học tập")
                    for (t in remember(ui.news?.year, LocalDate.now()) { newsTopics() }) {
                        Hairline(start = Gutter)
                        Switched(t.flag, t.name)
                    }
                    Hairline(start = Gutter)
                    LumusTextField(
                        s.keywords,
                        { save(s.copy(keywords = it)) },
                        Modifier.fillMaxWidth().padding(horizontal = Gutter, vertical = 12.dp),
                        label = "Từ khoá ưu tiên",
                        supportingText = "Luôn báo tin có từ khoá. Ngăn cách bằng dấu phẩy.",
                        placeholder = "Học bổng, TOEIC, đăng ký học phần",
                        nested = true,
                    )
                }
            }
            Group(Modifier.padding(top = 12.dp)) {
                Switched("Lessons", "Thay đổi lịch", heading = true)
                if (has("Lessons")) {
                    Hairline()
                    Switched("LessonsAuto", "Tự áp dụng lịch học và lịch thi rõ ràng")
                    Hairline(start = Gutter)
                    Switched("Moves", "Đề xuất dời hạn từ tin trường")
                }
            }
            Group(Modifier.padding(top = 12.dp)) {
                Switched("Forum", "Diễn đàn môn học", heading = true)
                Hairline()
                Switched("Materials", "Tài liệu và liên kết mới", heading = true)
            }
        }
        Group(Modifier.padding(top = 12.dp)) {
            Switched("Quiet", "Giờ yên lặng", heading = true)
            if (has("Quiet")) {
                Hairline()
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = Gutter, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Muted("Từ")
                    HourPicker("Giờ bắt đầu", s.quietStart) { save(s.copy(quietStart = it)) }
                    Muted("đến")
                    HourPicker("Giờ kết thúc", s.quietEnd) { save(s.copy(quietEnd = it)) }
                }
                Hairline(start = Gutter)
                Switched("Urgent", "Vẫn báo hạn nộp còn ≤ 1 giờ và ca thi còn ≤ 2 giờ")
            }
        }
        SectionHeader("Tự cập nhật")
        Group {
            Column(Modifier.padding(horizontal = Gutter, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Muted("Chế độ tiết kiệm pin có thể làm chậm cập nhật.")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (m in remember { syncChoices() }) {
                        val selected = s.syncMinutes == m
                        FilterChip(
                            selected = selected,
                            onClick = { save(s.copy(syncMinutes = m)) },
                            label = { Text("$m phút") },
                            colors = lumusFilterChipColors(),
                            border = lumusFilterChipBorder(selected),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun HourPicker(title: String, value: UInt, onPick: (UInt) -> Unit) {
    var open by remember { mutableStateOf(false) }
    LButton("%02d:00".format(value.toInt()), { open = true }, kind = Kind.Tint)
    if (open) ChoiceSheet(title, { open = false }) {
        items((0 until 24).toList(), key = { it }) { h ->
            ChoiceRow("%02d:00".format(h), h.toUInt() == value) {
                open = false
                onPick(h.toUInt())
            }
        }
    }
}

