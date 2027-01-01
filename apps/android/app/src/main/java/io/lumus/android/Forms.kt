package io.lumus.android

import androidx.compose.foundation.layout.PaddingValues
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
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

/** Stands where a digit was deleted, so the ones after it keep their places. */
private const val BLANK = '_'

// Keep separators out of the editable buffer so backspace always removes one digit.
internal fun String.digits() = filter { it in '0'..'9' }

private fun String.slots() = filter { it in '0'..'9' || it == BLANK }

/** The edit from this field to [new] with every digit in its own place: typing replaces, deleting leaves a gap. */
internal fun TextFieldValue.overtype(new: TextFieldValue, limit: Int): TextFieldValue {
    if (new.text == text) return new
    val caret = new.selection.end
    val tail = new.text.length - caret
    val end = text.length - tail
    if (end < 0 || text.substring(end) != new.text.substring(caret)) {
        return new.text.digits().take(limit).let { TextFieldValue(it, TextRange(it.length)) }
    }
    val start = text.commonPrefixWith(new.text).length.coerceAtMost(minOf(caret, end))
    val typed = new.text.substring(start, caret)
    val digits = typed.digits()
    if (typed.isNotEmpty() && digits.isEmpty()) return this
    val slots = StringBuilder(text)
    for (i in start until end) slots[i] = BLANK
    var at = start
    for (digit in digits) {
        if (at == limit) break
        if (at == slots.length) slots.append(digit) else slots[at] = digit
        at++
    }
    val raw = slots.trimEnd(BLANK).toString()
    return TextFieldValue(raw, TextRange(at.coerceAtMost(raw.length)))
}

/** A date or time field. [value] holds only the digits (and gaps); [format] lays them out. */
@Composable
internal fun DigitField(
    value: String,
    onValueChange: (String) -> Unit,
    limit: Int,
    format: (String) -> String,
    modifier: Modifier = Modifier,
    label: String? = null,
    placeholder: String? = null,
    supportingText: String? = null,
    isError: Boolean = false,
    nested: Boolean = false,
    imeAction: ImeAction = ImeAction.Default,
    enabled: Boolean = true,
    timeFirst: Boolean = false,
) {
    val raw = value.slots()
    var field by remember { mutableStateOf(TextFieldValue(raw, TextRange(raw.length))) }
    if (field.text != raw) field = TextFieldValue(raw, TextRange(raw.length))
    @Composable
    fun input(width: Modifier) {
        LumusTextField(
            field,
            {
                val next = field.overtype(it, limit)
                val changed = next.text != field.text
                field = next
                if (changed) onValueChange(next.text)
            },
            width,
            label = label,
            placeholder = placeholder,
            supportingText = supportingText,
            isError = isError,
            nested = nested,
            enabled = enabled,
            singleLine = true,
            visualTransformation = remember { dateMask(format) },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = imeAction),
        )
    }
    if (limit == 4) {
        input(modifier)
        return
    }
    val offset = if (timeFirst) 4 else 0
    val selected = runCatching { LocalDate.parse(dateText(raw.drop(offset).take(8)), strictDate) }.getOrNull()
    val pick = dayPicker(selected) { day ->
        val prefix = raw.take(offset).padEnd(offset, BLANK)
        onValueChange(prefix + day.format(strictDate).digits() + raw.drop(offset + 8))
    }
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        input(Modifier.weight(1f))
        IconButton(onClick = pick, enabled = enabled) {
            Icon(icon("today"), "Chọn ngày", Modifier.size(20.dp), tint = lumus.ink2)
        }
    }
}

/** A date and a time side by side, or one above the other when large text would cut the year off. */
@Composable
internal fun DateTimeRow(content: @Composable (part: (Float) -> Modifier) -> Unit) {
    val room = LocalConfiguration.current.screenWidthDp / LocalDensity.current.fontScale
    if (room < 340) Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { content { Modifier.fillMaxWidth() } }
    else Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { content { Modifier.weight(it) } }
}

internal fun dateText(digits: String) = maskDate(digits, true)
internal fun timeText(digits: String) = maskDate(digits, false)
/** dd/mm/yyyy hh:mm; the hour may be left out. */
internal fun dateTimeText(digits: String) = digits.slots().let {
    if (it.length <= 8) dateText(it) else dateText(it.take(8)) + " " + timeText(it.drop(8))
}

internal fun dateMask(format: (String) -> String) = VisualTransformation { raw ->
    val display = format(raw.text)
    val positions = display.indices.filter { display[it] in '0'..'9' || display[it] == BLANK }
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
    var time by remember(start) { mutableStateOf(start.due.substringBefore(' ', "").takeIf { ':' in it }.orEmpty().digits()) }
    var date by remember(start) { mutableStateOf(start.due.substringAfter(' ').takeIf { '/' in it }.orEmpty().digits()) }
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
            date = only.date.digits()
            time = only.time.digits()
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
                            date = h.date.digits()
                            time = h.time.digits()
                            dateError = null
                            timeError = null
                        },
                    ) {
                        Column(Modifier.padding(vertical = Gutter), verticalArrangement = Arrangement.spacedBy(4.dp)) {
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
            DateTimeRow { part ->
                DigitField(
                    date,
                    { touched = true; date = it; dateError = null },
                    8, ::dateText,
                    part(3f),
                    label = "Ngày",
                    placeholder = "dd/mm/yyyy",
                    isError = dateError != null,
                    supportingText = dateError,
                    imeAction = ImeAction.Next,
                )
                DigitField(
                    time,
                    { touched = true; time = it; timeError = null },
                    4, ::timeText,
                    part(2f),
                    label = "Giờ",
                    placeholder = "hh:mm",
                    isError = timeError != null,
                    supportingText = timeError,
                    imeAction = ImeAction.Next,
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
                            .heightIn(min = 56.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(task.done, null)
                        Text("Đã xong", Modifier.padding(start = 10.dp))
                    }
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
                val check = validateTask(task.title, date, time)
                titleError = check.titleError
                dateError = check.dateError
                timeError = check.timeError
                if (check.valid && !saving) {
                    saving = true
                    scope.launch {
                        val due = timeText(time) + " " + dateText(date)
                        val suggestion = if (reminder == null) start.correction(ui) else hints.firstOrNull {
                            !it.expired && it.date.digits() == date && it.time.digits() == time
                        }?.correction(start)
                        if (!model.saveTask(task.copy(due = due), suggestion)) saving = false
                    }
                }
            },
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
            enabled = !saving,
        )
    }
}

private val taskHours = listOf(72L to "3 ngày", 24L to "24 giờ", 6L to "6 giờ", 1L to "1 giờ")
private val examHours = listOf(168L to "7 ngày", 72L to "3 ngày", 24L to "24 giờ", 2L to "2 giờ")

/** A reminder hour picked while its type is off also turns the type on; otherwise it toggles. */
internal fun pickAhead(flags: List<String>, hours: List<Long>, need: List<String>, h: Long): Pair<List<String>, List<Long>> =
    if (flags.containsAll(need)) flags to (if (h in hours) hours - h else hours + h)
    else flags + (need - flags.toSet()) to (hours + h).distinct()

/** The desktop's notification settings: sources, reminders ahead, quiet hours and refresh interval. */
@Composable
fun AlertsScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    var custom by rememberSaveable { mutableStateOf(false) }
    val s = ui.alerts ?: return
    fun has(flag: String) = flag in s.flags
    fun save(next: AlertSettings) = model.saveAlerts(next)
    fun toggle(flag: String) = save(s.copy(flags = if (has(flag)) s.flags - flag else s.flags + flag))
    @Composable
    fun Switched(flag: String, title: String, sub: String? = null, heading: Boolean = false) {
        Row(
            Modifier.fillMaxWidth().rowBleed().toggleable(has(flag), role = Role.Switch) { toggle(flag) }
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
    fun Ahead(title: String, exam: Boolean) {
        val need = if (exam) listOf("Enabled", "Exams", "DueExam") else listOf("Enabled", "Deadline", "DueTask")
        val hours = if (exam) s.examHours else s.taskHours
        SectionHeader(title, top = 8.dp)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((h, label) in if (exam) examHours else taskHours) {
                val selected = s.flags.containsAll(need) && h in hours
                FilterChip(
                    selected = selected,
                    onClick = {
                        val (flags, next) = pickAhead(s.flags, hours, need, h)
                        save(if (exam) s.copy(flags = flags, examHours = next) else s.copy(flags = flags, taskHours = next))
                    },
                    label = { Text(label) },
                    colors = lumusFilterChipColors(),
                    border = lumusFilterChipBorder(selected),
                )
            }
        }
    }

    // No slack at the bottom: blocked and with quiet hours on, the page still has to fit.
    FadingColumn(modifier, contentPadding = PaddingValues(start = Gutter, end = Gutter, top = 8.dp, bottom = 8.dp)) {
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
        Ahead("Nhắc trước khi nộp", exam = false)
        Ahead("Nhắc trước giờ thi", exam = true)
        Group(Modifier.padding(top = 12.dp)) {
            Switched("Quiet", "Giờ yên lặng", heading = true)
            if (has("Quiet")) {
                Row(
                    Modifier.fillMaxWidth().padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Muted("Từ")
                    HourPicker("Giờ bắt đầu", s.quietStart) { save(s.copy(quietStart = it)) }
                    Muted("đến")
                    HourPicker("Giờ kết thúc", s.quietEnd) { save(s.copy(quietEnd = it)) }
                }
            }
        }
        SectionHeader("Chế độ nhắc", top = 8.dp)
        Group {
            // Only the chosen mode says what it covers, so the page stays on one screen.
            AlertMode.entries.forEach { ChoiceRow(it.label, mode == it, note = if (mode == it) it.covers else null) { model.preset(it) } }
            GroupRow(
                "Tuỳ chỉnh", if (mode == null) "Đang dùng lựa chọn riêng của bạn" else null,
                onClick = { custom = !custom },
            ) { Icon(icon(if (custom) "down" else "right"), if (custom) "Thu gọn" else "Mở rộng") }
        }
        if (custom) {
            Group(Modifier.padding(top = 12.dp)) {
                Switched("Deadline", "Deadline", heading = true)
                if (has("Deadline")) {
                    Switched("NewTask", "Bài tập mới")
                    Switched("ChangedTask", "Thay đổi hạn nộp")
                    Switched("DueTask", "Sắp đến hạn")
                }
            }
            Group(Modifier.padding(top = 12.dp)) {
                Switched("Exams", "Lịch thi", heading = true)
                if (has("Exams")) {
                    Switched("NewExam", "Có lịch thi mới")
                    Switched("ChangedExam", "Đổi ngày, giờ hoặc phòng thi")
                    Switched("DueExam", "Sắp đến giờ thi")
                }
            }
            Group(Modifier.padding(top = 12.dp)) {
                Switched("News", "Tin trường", heading = true)
                if (has("News")) {
                    Switched("AllStudents", "Cả tin ngoài hồ sơ học tập")
                    for (t in remember(ui.news?.year, LocalDate.now()) { newsTopics() }) {
                        Switched(t.flag, t.name)
                    }
                    LumusTextField(
                        s.keywords,
                        { save(s.copy(keywords = it)) },
                        Modifier.fillMaxWidth().padding(vertical = 12.dp),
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
                    Switched("LessonsAuto", "Tự áp dụng khi diễn đàn môn báo rõ")
                    Switched("Moves", "Đề xuất dời hạn từ tin trường")
                }
            }
            Group(Modifier.padding(top = 12.dp)) {
                Switched("Forum", "Diễn đàn môn học", heading = true)
                Switched("Materials", "Tài liệu và liên kết mới", heading = true)
            }
            if (has("Quiet")) Group(Modifier.padding(top = 12.dp)) {
                Switched("Urgent", "Vẫn báo hạn nộp còn ≤ 1 giờ và ca thi còn ≤ 2 giờ")
            }
            SectionHeader("Tự cập nhật")
            Group {
                Column(Modifier.padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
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

