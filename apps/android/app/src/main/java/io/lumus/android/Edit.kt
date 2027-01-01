package io.lumus.android

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.lumus_core.EditForm
import uniffi.lumus_core.EditKind
import uniffi.lumus_core.SchoolTime
import uniffi.lumus_core.editSchool
import uniffi.lumus_core.editWarning

/** The form on screen; [chat] is set when it came from a card in Hỏi Lumus. */
class Editing internal constructor(val form: EditForm, internal val chat: LumusChat? = null)

internal const val MINE = "Bạn đã sửa"

/** "13:00" from the digits of a time field, or empty while it is not a time. */
internal fun typedClock(digits: String): String {
    if (digits.length != 4 || !digits.all { it in '0'..'9' }) return ""
    val text = "${digits.take(2)}:${digits.drop(2)}"
    return if (runCatching { LocalTime.parse(text) }.isSuccess) text else ""
}

/** A lesson moved to another hour stays as long as it was, inside its day. */
internal fun movedEnd(start: String, end: String, to: String): String {
    val from = runCatching { LocalTime.parse(start) }.getOrNull() ?: return end
    val until = runCatching { LocalTime.parse(end) }.getOrNull() ?: return end
    val moved = runCatching { LocalTime.parse(to) }.getOrNull() ?: return end
    val minutes = moved.toSecondOfDay() / 60 + (until.toSecondOfDay() - from.toSecondOfDay()) / 60
    return LocalTime.ofSecondOfDay(minOf(minutes, 24 * 60 - 1) * 60L).format(DateTimeFormatter.ofPattern("HH:mm"))
}

private val reminders = listOf(null, 30u, 60u, 180u, 1440u)

// Only a lesson is silent without one: the rest keep the usual reminders from Cài đặt.
internal fun reminderLabel(minutes: UInt?, lesson: Boolean): String {
    val m = minutes?.toInt() ?: return if (lesson) "Không nhắc" else "Không"
    return when {
        m % 1440 == 0 -> "${m / 1440} ngày"
        m % 60 == 0 -> "${m / 60} giờ"
        m > 60 -> "${m / 60} giờ ${m % 60} phút"
        else -> "$m phút"
    }
}

/** "09:30, Thứ Năm 07/01, F102" */
internal fun schoolText(school: SchoolTime): String {
    val date = dayOf(school.at)
    return listOf(clockText(school.at), "${weekday(date)} ${shortDate(date)}", school.room)
        .filter(String::isNotBlank).joinToString(", ")
}

/** Something worth knowing before saving or agreeing. */
@Composable
internal fun WarningLine(text: String, modifier: Modifier = Modifier) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Icon(icon("clock"), null, Modifier.size(18.dp), tint = lumus.amber)
        Text(text, style = MaterialTheme.typography.bodyMedium, color = lumus.amber)
    }
}

/** Shows the month in Lumus's colours and Vietnamese; call the result to open it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun dayPicker(selected: LocalDate?, onPick: (LocalDate) -> Unit): () -> Unit {
    var open by remember { mutableStateOf(false) }
    if (open) {
        // The picker refuses a year it does not list, such as one still being typed.
        val day = selected?.takeIf { it.year in DatePickerDefaults.YearRange } ?: LocalDate.now()
        val state = remember { DatePickerState(Locale.forLanguageTag("vi-VN"), day.toEpochDay() * DAY_MS) }
        val colors = DatePickerDefaults.colors(containerColor = lumus.sheet)
        DatePickerDialog(
            onDismissRequest = { open = false },
            confirmButton = {
                TextButton({
                    state.selectedDateMillis?.let { onPick(LocalDate.ofEpochDay(it / DAY_MS)) }
                    open = false
                }) { Text("Chọn") }
            },
            dismissButton = { TextButton({ open = false }) { Text("Huỷ") } },
            colors = colors,
        ) { DatePicker(state, title = null, headline = null, showModeToggle = false, colors = colors) }
    }
    return { open = true }
}

private const val DAY_MS = 86_400_000L

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
internal fun EditSheet(editing: Editing, model: LumusModel) {
    val start = editing.form
    val scope = rememberCoroutineScope()
    var form by remember(editing) { mutableStateOf(start) }
    var from by remember(editing) { mutableStateOf(start.start.digits()) }
    var until by remember(editing) { mutableStateOf(start.end.digits()) }
    var untilTouched by remember(editing) { mutableStateOf(false) }
    var warning by remember(editing) { mutableStateOf("") }
    var error by remember(editing) { mutableStateOf<String?>(null) }
    var saving by remember(editing) { mutableStateOf(false) }
    val kind = start.kind
    val lesson = kind == EditKind.LESSON
    val current = form.copy(start = typedClock(from), end = if (lesson) typedClock(until) else "")
    val school = start.school
    // Without a mark the form starts at the course's own deadline.
    val real = if (kind != EditKind.DEADLINE) null else school?.at
        ?: parseDue("${start.start} ${displayDate(start.day)}")
    LaunchedEffect(current) {
        warning = withContext(Dispatchers.IO) { editWarning(current) }
    }
    fun save(next: suspend () -> EditForm) {
        if (saving) return
        saving = true
        error = null
        scope.launch {
            error = model.saveEdit(next())
            saving = false
        }
    }
    fun backToSchool() = save { withContext(Dispatchers.IO) { editSchool(current) } }
    val pickDay = dayPicker(runCatching { LocalDate.parse(form.day) }.getOrNull()) {
        form = form.copy(day = it.toString())
        error = null
    }
    ModalBottomSheet(
        onDismissRequest = model::closeEdit,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = MaterialTheme.colorScheme.surface,
    ) {
        Column(Modifier.fillMaxWidth().page().padding(horizontal = 20.dp).padding(bottom = 8.dp)) {
            // The fields scroll on a small screen; Lưu stays above the keyboard.
            val scroll = rememberScrollState()
            ScrollFadeBox(scroll, Modifier.weight(1f, fill = false), MaterialTheme.colorScheme.surface) {
            Column(Modifier.verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Column {
                    Text(if (kind == EditKind.DEADLINE) "Mốc của bạn" else start.name.ifBlank { "Thêm việc" },
                        style = MaterialTheme.typography.titleLarge)
                    if (kind == EditKind.DEADLINE) Muted(listOf(start.name, start.about).filter(String::isNotBlank).joinToString(", "), maxLines = 2)
                    if (real != null) Muted("Hạn thật: ${clockText(real)}, ${weekday(dayOf(real))} ${shortDate(dayOf(real))}")
                    else if (school != null && !start.moved) Muted("Trường xếp: ${schoolText(school)}")
                }
                if (start.moved && school != null) Column {
                    WarningLine("Trường vừa đổi thành ${schoolText(school)}")
                    FlowRow(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Pill("Giữ giờ của mình", { save { current } }, height = 44.dp, enabled = !saving)
                        Pill("Dùng giờ của trường", ::backToSchool, height = 44.dp, enabled = !saving)
                    }
                }
                val off = lesson && form.off
                val dim = if (off) Modifier.alpha(.4f) else Modifier
                if (kind == EditKind.TASK) LumusTextField(
                    form.name, { form = form.copy(name = it); error = null }, Modifier.fillMaxWidth(),
                    label = "Tên việc", singleLine = true, nested = true,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                )
                // The same label, box and height as the app's text fields around it.
                Column(dim) {
                    Text("Ngày", Modifier.padding(bottom = 6.dp), style = MaterialTheme.typography.labelLarge, color = lumus.ink2)
                    Row(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(lumus.soft)
                            .border(1.dp, lumus.line.copy(alpha = if (lumus.dark) .7f else .55f), RoundedCornerShape(14.dp))
                            .clickable(enabled = !off, onClickLabel = "Chọn ngày", role = Role.Button, onClick = pickDay)
                            .heightIn(min = 48.dp).padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        val date = runCatching { LocalDate.parse(form.day) }.getOrNull()
                        Text(date?.let { "${weekday(it)}, ${displayDate(form.day)}" } ?: "Chọn ngày",
                            Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                        Icon(icon("today"), null, Modifier.size(20.dp), tint = lumus.ink2)
                    }
                }
                fun typeStart(digits: String) {
                    from = digits
                    error = null
                    val to = typedClock(digits)
                    if (lesson && !untilTouched && to.isNotEmpty()) until = movedEnd(start.start, start.end, to).digits()
                }
                Row(dim, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    DigitField(
                        from, ::typeStart, 4, ::timeText, Modifier.weight(1f),
                        label = when (kind) { EditKind.LESSON -> "Vào học"; EditKind.EXAM -> "Giờ thi"; else -> "Giờ" },
                        placeholder = "hh:mm", nested = true, imeAction = ImeAction.Done, enabled = !off,
                    )
                    if (lesson) DigitField(
                        until, { until = it; untilTouched = true; error = null }, 4, ::timeText, Modifier.weight(1f),
                        label = "Tan học", placeholder = "hh:mm", nested = true, imeAction = ImeAction.Done, enabled = !off,
                    )
                }
                if (lesson || kind == EditKind.EXAM) LumusTextField(
                    form.room, { form = form.copy(room = it.take(60)); error = null }, dim.fillMaxWidth(),
                    label = "Phòng", singleLine = true, nested = true, enabled = !off,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                )
                if (lesson && start.repeats) Segmented(
                    listOf("Chỉ buổi này", "Từ buổi này trở đi"), if (form.lasting) 1 else 0,
                    { if (!off) form = form.copy(lasting = it == 1) }, dim,
                )
                Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(if (form.kind == EditKind.LESSON) "Nhắc tôi trước" else "Nhắc thêm trước", Modifier.weight(1f))
                    var open by remember { mutableStateOf(false) }
                    Box {
                        Row(
                            Modifier.clip(CircleShape).background(lumus.soft).clickable(role = Role.DropdownList) { open = true }
                                .heightIn(min = 48.dp).padding(horizontal = 16.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(reminderLabel(form.before, form.kind == EditKind.LESSON), style = MaterialTheme.typography.labelLarge)
                            Spacer(Modifier.width(6.dp))
                            Icon(icon("down"), null, Modifier.size(16.dp))
                        }
                        DropdownMenu(open, { open = false }, containerColor = MaterialTheme.colorScheme.surface) {
                            for (minutes in (reminders + start.before).distinct()) DropdownMenuItem(
                                { Text(reminderLabel(minutes, form.kind == EditKind.LESSON)) },
                                { form = form.copy(before = minutes); open = false },
                            )
                        }
                    }
                }
                if (lesson) Row(
                    Modifier.fillMaxWidth().toggleable(form.off, role = Role.Switch) { form = form.copy(off = it); error = null }
                        .heightIn(min = 48.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Nghỉ buổi này", Modifier.weight(1f))
                    Switch(form.off, null)
                }
                if (warning.isNotEmpty()) WarningLine(warning)
                error?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium) }
            }
            }
            Pill("Lưu", { save { current } }, Modifier.fillMaxWidth().padding(top = 12.dp), primary = true, height = 54.dp, enabled = !saving)
            if (school != null && !start.moved) Pill(
                "Về giờ của trường", ::backToSchool, Modifier.fillMaxWidth(), height = 48.dp, bare = lumus.ink2, enabled = !saving,
            )
        }
    }
}
