package io.lumus.android

import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.google.android.gms.auth.api.identity.AuthorizationRequest
import com.google.android.gms.auth.api.identity.AuthorizationResult
import com.google.android.gms.auth.api.identity.Identity
import com.google.android.gms.common.api.Scope
import com.google.android.gms.tasks.Tasks
import org.json.JSONObject
import java.time.*
import java.time.format.DateTimeFormatter
import java.util.concurrent.TimeUnit
import uniffi.lumus_core.googleCalendar

internal const val GOOGLE_CAL_AUTH = "https://www.googleapis.com/auth/calendar."
internal fun googleCalendarAuthRequest() = AuthorizationRequest.builder().setRequestedScopes(buildList {
    add(Scope("openid"))
    add(Scope("email"))
    add(Scope(GOOGLE_CAL_AUTH + "app.created"))
    add(Scope(GOOGLE_CAL_AUTH + "calendarlist.readonly"))
}).build()
private fun request() = googleCalendarAuthRequest()

data class GoogleData(val email: String = "", val target: String = "",
    val at: Long = 0, val error: String = "", val options: List<Pair<String,String>> = emptyList(),
    val events: List<GoogleEvent> = emptyList(),
    val lessons: Boolean = false, val exams: Boolean = false,
    val deadlines: Boolean = false, val personal: Boolean = false) {
    val hasSelection get() = lessons || exams || deadlines || personal
}

data class GoogleEvent(val raw: String, val source: String, val editable: Boolean) {
    private val data = JSONObject(raw)
    val key = data.getString("calendar") + "/" + data.getString("id")
    val start = data.getString("start")
    val end = data.getString("end")
    val title = data.getString("title").ifBlank { "Không có tiêu đề" }
    val location = data.optString("location")
    val link = data.optString("link")
    val series = data.optString("series").isNotEmpty()
    val time = if (start.length == 10) "Cả ngày" else start.substring(11,16) + "–" + end.substring(11,16)
    fun item(day: LocalDate): CalendarItem {
        val t = if (start.length == 10 || start.take(10) != day.toString()) day.atStartOfDay() else LocalDateTime.parse(start)
        return CalendarItem(t.atZone(ZoneId.systemDefault()).toEpochSecond(), CalendarKind.Personal, key, google = this)
    }
}

fun googleOn(start: String, end: String, day: LocalDate) =
    start.take(10) <= day.toString() && (end.take(10) > day.toString() ||
        end.take(10) == day.toString() && end.length > 10 && !end.endsWith("T00:00:00"))

fun googleData(): GoogleData {
    val o = JSONObject(googleCalendar("", "read"))
    val target = o.optString("calendar")
    val options = o.optJSONArray("options")
    val rows = o.optJSONArray("rows")
    val kinds = o.optJSONObject("kinds")
    return GoogleData(o.optString("email"), target, o.optLong("at"),
        if (o.isNull("error")) "" else o.getString("error"),
        List(options?.length() ?: 0) { options!!.getJSONArray(it).let { a -> a.getString(0) to a.getString(1) } },
        List(rows?.length() ?: 0) {
            val row = rows!!.getJSONObject(it)
            val e = row.getJSONObject("event")
            GoogleEvent(e.toString(), row.getString("source"), target == e.getString("calendar") && e.optString("mark").isEmpty())
        }.distinctBy { it.key },
        lessons = kinds?.optBoolean("lessons", false) ?: false,
        exams = kinds?.optBoolean("exams", false) ?: false,
        deadlines = kinds?.optBoolean("deadlines", false) ?: false,
        personal = kinds?.optBoolean("personal", false) ?: false)
}

// Workers may reuse an existing grant, but never launch consent UI.
fun syncGoogle(context: Context, cmd: String, granted: String? = null) {
    if (cmd == "disconnect") { googleCalendar("", cmd); return }
    if (cmd.substringBefore(':') in listOf("event","local","remote","kind")) googleCalendar("", cmd)
    val cached = googleData()
    if (!cached.hasSelection) return
    if (cmd.startsWith("kind:") && (cached.email.isBlank() || cached.target.isBlank() || cached.at == 0L)) return
    if (cached.email.isBlank() && granted == null) return
    val token = granted ?: Tasks.await(Identity.getAuthorizationClient(context).authorize(request()),
        25, TimeUnit.SECONDS).accessToken ?: error("Cần kết nối lại Google Calendar.")
    if (cmd == "connect") {
        googleCalendar(token, "connect")
        val after = googleData()
        if (after.target.isNotBlank() && after.at > 0L) googleCalendar(token, "sync")
        return
    }
    if (cmd == "dedup") {
        googleCalendar(token, "dedup")
        return
    }
    if (cmd == "create" || cmd.startsWith("target:")) {
        googleCalendar(token, cmd)
        googleCalendar(token, "sync:force")
        return
    }
    googleCalendar(token, if (cmd == "sync:force" || cmd.startsWith("kind:")) "sync:force" else "sync")
}

internal fun LazyListScope.googleCalendarSyncItems(
    ui: UiState,
    model: LumusModel,
    message: String,
    onAuthorize: () -> Unit,
) {
    val g = ui.google
    val choices = listOf(
        Triple("Lịch học", g.lessons, "lessons"),
        Triple("Lịch thi", g.exams, "exams"),
        Triple("Hạn nộp", g.deadlines, "deadlines"),
        Triple("Việc riêng", g.personal, "personal"),
    )
    item("gcal-status") {
        Group {
            GroupRow(
                g.email.ifEmpty { "Lịch trên các thiết bị" },
                when {
                    g.email.isEmpty() -> if (g.hasSelection) "Bấm Kết nối để chọn tài khoản Google." else "Chọn ít nhất một mục bên dưới."
                    g.at == 0L && g.target.isNotEmpty() -> "Đã chọn lịch hiện có để ghi đè. Kiểm tra các mục bên dưới rồi bấm Đồng bộ ngay."
                    g.at == 0L -> "Chọn các mục cần đồng bộ và lịch đích bên dưới."
                    else -> "Từ hôm qua đến hết 35 ngày tới\nCập nhật ${clockText(g.at)} ngày ${dateText(g.at)}"
                },
            )
            if (ui.googleBusy) {
                Hairline(start = Gutter)
                GroupRow("Đang đồng bộ…")
            } else if (g.email.isEmpty()) {
                Hairline(start = Gutter)
                GroupRow(
                    "Kết nối",
                    onClick = if (g.hasSelection) onAuthorize else null,
                    titleColor = if (g.hasSelection) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
                    chevron = g.hasSelection,
                )
            } else {
                if (g.hasSelection) {
                    for ((name, cmd) in g.options) {
                        Hairline(start = Gutter)
                        GroupRow(name, onClick = { model.google(cmd) }, chevron = true)
                    }
                    Hairline(start = Gutter)
                    GroupRow(
                        if (g.error.isNotEmpty() || ui.googleError.isNotEmpty()) "Kết nối lại" else "Làm mới danh sách lịch",
                        onClick = onAuthorize,
                    )
                }
                Hairline(start = Gutter)
                GroupRow("Ngắt kết nối", "Giữ lịch trên Google và việc riêng trên máy.", onClick = { model.google("disconnect") })
            }
            val error = message.ifEmpty { ui.googleError }.ifEmpty { g.error }
            if (error.isNotEmpty()) {
                Hairline(start = Gutter)
                GroupRow(error, titleColor = MaterialTheme.colorScheme.error)
            }
        }
    }
    item("gcal-kinds-header") { SectionHeader("Mục đồng bộ") }
    item("gcal-kinds") {
        Group {
            choices.forEachIndexed { index, (title, selected, key) ->
                if (index > 0) Hairline(start = Gutter)
                GroupRow(
                    title,
                    onClick = if (ui.googleBusy) null else ({ model.google("kind:$key") }),
                    switchState = selected,
                    trailing = {
                        val colors = MaterialTheme.colorScheme
                        Switch(
                            checked = selected, onCheckedChange = null, enabled = !ui.googleBusy,
                            colors = SwitchDefaults.colors(
                                checkedTrackColor = colors.primary,
                                checkedThumbColor = colors.onPrimary,
                                uncheckedTrackColor = colors.surface,
                                uncheckedThumbColor = colors.onSurfaceVariant,
                                uncheckedBorderColor = colors.onSurfaceVariant,
                            ),
                        )
                    },
                )
            }
        }
    }
}

@Composable
fun GoogleRow(event: GoogleEvent, model: LumusModel) {
    val context = LocalContext.current
    var edit by remember(event.raw) { mutableStateOf(false) }
    GroupRow(event.title, listOf(event.time, event.source, event.location).filter(String::isNotBlank).joinToString(", "),
        onClick = if (event.editable) ({ edit = true }) else if (event.link.isNotEmpty()) ({ openLink(context, event.link) }) else null)
    if (edit) GoogleEditor(model, LocalDate.parse(event.start.take(10)), event) { edit = false }
}

@Composable
fun GoogleEditor(model: LumusModel, date: LocalDate, event: GoogleEvent?, close: () -> Unit) {
    val context = LocalContext.current
    var title by remember { mutableStateOf(event?.title.orEmpty()) }
    var location by remember { mutableStateOf(event?.location.orEmpty()) }
    val fmt = DateTimeFormatter.ofPattern("dd/MM/uuuu HH:mm").withResolverStyle(java.time.format.ResolverStyle.STRICT)
    fun show(s: String?, hour: Int) = if (s?.length == 10) LocalDate.parse(s).format(DateTimeFormatter.ofPattern("dd/MM/uuuu"))
        else (s?.let { LocalDateTime.parse(it) } ?: date.atTime(hour,0)).format(fmt)
    var start by remember { mutableStateOf(show(event?.start,9)) }
    var end by remember { mutableStateOf(show(event?.end,10)) }
    var deleting by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf(false) }
    fun save() {
        fun parse(s: String) = if (s.trim().length == 10) LocalDate.parse(s.trim(),fmtDate).toString()
            else LocalDateTime.parse(s.trim(),fmt).format(DateTimeFormatter.ofPattern("uuuu-MM-dd'T'HH:mm:ss"))
        runCatching {
            val a = parse(start)
            val b = parse(end)
            require(title.isNotBlank() && a.length == b.length && a < b)
            val today = LocalDate.now()
            require(deleting || (-1L..35L).any { googleOn(a,b,today.plusDays(it)) })
            val obj = event?.let { JSONObject(it.raw) } ?: JSONObject()
            if (deleting) obj.put("deleted",true)
            else obj.put("title",title.trim()).put("location",location.trim()).put("start",a).put("end",b)
            model.google("event:" + obj.toString())
            close()
        }.onFailure { error = true }
    }
    AlertDialog(
        onDismissRequest = close,
        containerColor = MaterialTheme.colorScheme.surface,
        title = { Text(if (deleting) "Xoá sự kiện?" else if (event?.series == true) "Sửa lần này" else "Sự kiện Lumus") },
        text = {
            FadingColumn(
                color = MaterialTheme.colorScheme.surface,
                contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (deleting) Text(title) else {
                    LumusTextField(title, { title = it; error = false }, Modifier.fillMaxWidth(), label = "Tên sự kiện", placeholder = "Nhập tên sự kiện", singleLine = true, nested = true)
                    LumusTextField(start, { start = it; error = false }, Modifier.fillMaxWidth(), label = "Bắt đầu", placeholder = "dd/mm/yyyy hh:mm", singleLine = true, nested = true)
                    LumusTextField(end, { end = it; error = false }, Modifier.fillMaxWidth(), label = "Kết thúc", placeholder = "dd/mm/yyyy hh:mm", singleLine = true, nested = true)
                    Muted("dd/mm/yyyy hh:mm. Bỏ giờ cho sự kiện cả ngày, ngày kết thúc không tính.")
                    LumusTextField(location, { location = it; error = false }, Modifier.fillMaxWidth(), label = "Địa điểm", placeholder = "Không bắt buộc", singleLine = true, nested = true)
                    if (error) Text("Kiểm tra tên và thời gian từ hôm qua đến 35 ngày tới.", color = MaterialTheme.colorScheme.error)
                    if (event != null) {
                        if (event.link.isNotEmpty()) TextButton({ openLink(context, event.link) }) { Text(if (event.series) "Sửa cả chuỗi trên Google" else "Mở trên Google") }
                        TextButton({ deleting = true }) {
                            Text(if (event.series) "Xoá lần này" else "Xoá sự kiện", color = MaterialTheme.colorScheme.error)
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton({ save() }) {
                Text(if (deleting) "Xoá" else "Lưu", color = if (deleting) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary)
            }
        },
        dismissButton = { TextButton(close) { Text("Huỷ") } },
    )
}
private val fmtDate = DateTimeFormatter.ofPattern("dd/MM/uuuu").withResolverStyle(java.time.format.ResolverStyle.STRICT)
