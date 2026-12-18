package io.lumus.android

import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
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

private const val AUTH = "https://www.googleapis.com/auth/calendar."
private fun request() = AuthorizationRequest.builder().setRequestedScopes(buildList {
    add(Scope("openid"))
    add(Scope("email"))
    add(Scope(AUTH + "app.created"))
    add(Scope(AUTH + "calendarlist.readonly"))
}).build()

data class GoogleData(val email: String = "", val target: String = "",
    val at: Long = 0, val error: String = "", val options: List<Pair<String,String>> = emptyList(),
    val events: List<GoogleEvent> = emptyList(),
    val lessons: Boolean = true, val exams: Boolean = true,
    val deadlines: Boolean = true, val personal: Boolean = true)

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
        lessons = kinds?.optBoolean("lessons", true) ?: true,
        exams = kinds?.optBoolean("exams", true) ?: true,
        deadlines = kinds?.optBoolean("deadlines", true) ?: true,
        personal = kinds?.optBoolean("personal", true) ?: true)
}

// Workers may reuse an existing grant, but never launch consent UI.
fun syncGoogle(context: Context, cmd: String, granted: String? = null) {
    if (cmd == "disconnect") { googleCalendar("", cmd); return }
    if (cmd.substringBefore(':') in listOf("event","local","remote","kind")) googleCalendar("", cmd)
    val cached = googleData()
    if (cmd.startsWith("kind:") && cached.target.isBlank()) return
    if (cached.email.isBlank() && granted == null) return
    val token = granted ?: Tasks.await(Identity.getAuthorizationClient(context).authorize(request()),
        25, TimeUnit.SECONDS).accessToken ?: error("Cần kết nối lại Google Calendar.")
    if (cmd in listOf("connect","create") || cmd.startsWith("target:")) googleCalendar(token, cmd)
    googleCalendar(token, if (cmd == "sync:force" || cmd.startsWith("kind:")) "sync:force" else "sync")
}

@Composable
fun GoogleSettings(ui: UiState, model: LumusModel, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val g = ui.google
    var message by remember { mutableStateOf("") }
    fun accept(result: AuthorizationResult?) {
        val token = result?.accessToken
        val scopes = result?.grantedScopes.orEmpty()
        when {
            token.isNullOrBlank() -> message = "Chưa cấp quyền Google Calendar."
            AUTH + "app.created" !in scopes || AUTH + "calendarlist.readonly" !in scopes ->
                message = "Cần quyền xem danh sách lịch và quản lý lịch Lumus."
            else -> model.google("connect", token)
        }
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) {
        accept(runCatching { Identity.getAuthorizationClient(context).getAuthorizationResultFromIntent(it.data) }.getOrNull())
    }
    fun authorize() {
        message = ""
        val failed = "Không thể kết nối. Kiểm tra Dịch vụ Google Play và cấu hình OAuth của bản cài."
        runCatching {
            Identity.getAuthorizationClient(context).authorize(request())
                .addOnSuccessListener { r ->
                    val pending = r.pendingIntent
                    if (pending == null) accept(r)
                    else runCatching { launcher.launch(IntentSenderRequest.Builder(pending).build()) }.onFailure { message = failed }
                }.addOnFailureListener { message = failed }
        }.onFailure { message = failed }
    }
    SectionHeader("Google Calendar")
    Group(modifier) {
        GroupRow(g.email.ifEmpty { "Lịch trên các thiết bị" }, if (g.email.isEmpty())
            "Chỉ đồng bộ sự kiện trong lịch do Lumus tạo." else
            "Từ hôm qua đến hết 35 ngày tới" + if (g.at > 0) "\nCập nhật ${clockText(g.at)} ngày ${dateText(g.at)}" else "")
        if (ui.googleBusy) {
            Hairline(start = Gutter)
            GroupRow("Đang đồng bộ…")
        } else {
            if (g.email.isEmpty()) {
                Hairline(start = Gutter)
                GroupRow("Kết nối", onClick = { authorize() }, chevron = true)
            } else {
                @Composable
                fun kindRow(title: String, note: String?, on: Boolean, key: String) {
                    Hairline(start = Gutter)
                    GroupRow(
                        title,
                        note,
                        onClick = { model.google("kind:$key") },
                        switchState = on,
                        trailing = { Switch(checked = on, onCheckedChange = null) },
                    )
                }
                kindRow("Lịch học", "Tắt nếu bạn đã tự tạo lịch học trên Google Calendar", g.lessons, "lessons")
                kindRow("Lịch thi", null, g.exams, "exams")
                kindRow("Hạn nộp", null, g.deadlines, "deadlines")
                kindRow("Việc riêng", null, g.personal, "personal")
                for ((name, cmd) in g.options) {
                    Hairline(start = Gutter)
                    GroupRow(name, onClick = { model.google(cmd) }, chevron = true)
                }
                Hairline(start = Gutter)
                GroupRow(if (g.error.isNotEmpty() || ui.googleError.isNotEmpty()) "Kết nối lại" else "Làm mới danh sách lịch", onClick = { authorize() })
                Hairline(start = Gutter)
                GroupRow("Ngắt kết nối", "Giữ lịch trên Google và việc riêng trên máy.", onClick = { model.google("disconnect") })
            }
        }
        val error = message.ifEmpty { ui.googleError }.ifEmpty { g.error }
        if (error.isNotEmpty()) {
            Hairline(start = Gutter)
            GroupRow(error, titleColor = MaterialTheme.colorScheme.error)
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
                    OutlinedTextField(title, { title = it; error = false }, Modifier.fillMaxWidth(), label = { Text("Tên sự kiện") })
                    OutlinedTextField(start, { start = it; error = false }, Modifier.fillMaxWidth(), label = { Text("Bắt đầu") }, singleLine = true)
                    OutlinedTextField(end, { end = it; error = false }, Modifier.fillMaxWidth(), label = { Text("Kết thúc") }, singleLine = true)
                    Muted("dd/mm/yyyy hh:mm. Bỏ giờ cho sự kiện cả ngày, ngày kết thúc không tính.")
                    OutlinedTextField(location, { location = it; error = false }, Modifier.fillMaxWidth(), label = { Text("Địa điểm") })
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
