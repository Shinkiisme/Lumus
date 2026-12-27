package io.lumus.android

import android.accounts.Account
import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import com.google.android.gms.auth.api.identity.AuthorizationRequest
import com.google.android.gms.auth.api.identity.AuthorizationResult
import com.google.android.gms.auth.api.identity.Identity
import com.google.android.gms.common.api.Scope
import com.google.android.gms.tasks.Tasks
import org.json.JSONObject
import java.util.concurrent.TimeUnit
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.alertSettings
import uniffi.lumus_core.classroomData
import uniffi.lumus_core.classroomFail
import uniffi.lumus_core.classroomSync
import uniffi.lumus_core.studies

internal val LocalClassroom = compositionLocalOf { ClassroomData() }

internal const val CLASSROOM_NOTICE = "io.lumus.android.CLASSROOM_NOTICE"

data class ClassroomWork(val id: ULong, val title: String, val status: String, val link: String, val due: Long?)
data class ClassroomCourse(
    val id: String, val name: String, val group: String, val reason: String,
    val mode: String, val follow: Boolean, val work: List<ClassroomWork>,
)
data class ClassroomData(
    val email: String = "", val at: Long = 0, val error: String = "",
    val classes: List<ClassroomCourse> = emptyList(),
) {
    val status = classes.asSequence().filter { it.follow }.flatMap { it.work }.associate { it.id to it.status }
}

internal fun parseClassroom(json: String): ClassroomData {
    val data = JSONObject(json)
    val classes = data.getJSONArray("classes")
    return ClassroomData(data.getString("email"), data.getLong("at"), data.getString("error"),
        List(classes.length()) { i ->
            val c = classes.getJSONObject(i)
            val work = c.getJSONArray("work")
            ClassroomCourse(c.getString("id"), c.getString("name"), c.getString("group"), c.getString("reason"),
                c.getString("mode"), c.getBoolean("follow"), List(work.length()) { j ->
                    val w = work.getJSONObject(j)
                    ClassroomWork(w.getLong("id").toULong(), w.getString("title"), w.getString("status"),
                        w.getString("link"), if (w.isNull("due")) null else w.getLong("due"))
                })
        })
}

internal fun hasDirectLink(link: String) =
    link.isNotEmpty() && link != "https://classroom.google.com/"

internal fun mergeClassroomAgenda(
    current: Deadlines?,
    cached: Deadlines?,
    hasCourses: Boolean?,
    connected: Boolean,
): Deadlines? = when {
    hasCourses == false -> cached?.takeIf { connected }?.onlyClassroom()
    current == null -> cached
    else -> current.withClassroom(cached)
}

internal fun Deadlines.onlyClassroom() =
    copy(items = items.filter { it.site == CLASSROOM }, failures = emptyList(), quizMissing = false)

// A delayed Courses result must not restore a disconnected or hidden class, nor lose a new one.
internal fun Deadlines.withClassroom(source: Deadlines?): Deadlines {
    val keep = items.filterNot { it.site == CLASSROOM }
    val fresh = source?.items.orEmpty().filter { it.site == CLASSROOM }
    return copy(items = (keep + fresh).sortedBy { it.due })
}

private const val SCOPE = "https://www.googleapis.com/auth/classroom."
private const val RECONNECT = "Cần kết nối lại Classroom để tiếp tục đồng bộ."
private const val PLAY_ERROR = "Không kết nối được Google. Kiểm tra mạng và Dịch vụ Google Play."
internal fun hasClassroomScopes(scopes: List<String>) =
    SCOPE + "courses.readonly" in scopes &&
        (SCOPE + "coursework.me.readonly" in scopes || SCOPE + "student-submissions.me.readonly" in scopes)

private fun classroomRequest(email: String) = AuthorizationRequest.builder()
    .setRequestedScopes(listOf(Scope("openid"), Scope("email"),
        Scope(SCOPE + "courses.readonly"), Scope(SCOPE + "coursework.me.readonly")))
    .apply { if (email.isNotBlank()) setAccount(Account(email, "com.google")) }
    .build()

internal fun shouldLaunchConsent(interactive: Boolean, hasResolution: Boolean) = interactive && hasResolution
internal fun classroomDue(at: Long, now: Long, minutes: Int) =
    at <= 0 || now < at || now - at >= minutes * 60L

// Runs on IO. Never launch a consent activity while refreshing the existing account.
internal fun syncClassroomAccount(context: Context, force: Boolean) {
    if (!studies().ready) return
    val data = JSONObject(classroomData())
    val email = data.getString("email")
    if (email.isBlank()) return
    if (!force && !classroomDue(data.getLong("at"), System.currentTimeMillis() / 1000,
            alertSettings().syncMinutes.toInt())) return
    val grant = runCatching {
        Tasks.await(Identity.getAuthorizationClient(context).authorize(classroomRequest(email)), 25, TimeUnit.SECONDS)
    }.getOrNull()
    val token = grant?.accessToken
    if (token.isNullOrBlank() || !hasClassroomScopes(grant?.grantedScopes.orEmpty())) {
        if (JSONObject(classroomData()).getString("email") == email) {
            classroomFail(if (grant == null) PLAY_ERROR else RECONNECT)
        }
        return
    }
    if (JSONObject(classroomData()).getString("email") == email) classroomSync(token, false)
}

@Composable
fun ClassroomSettings(ui: UiState, model: LumusModel) {
    val context = LocalContext.current
    val data = ui.classroom
    val connected = data.email.isNotBlank()
    var authorizing by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf("") }
    var manage by remember(data.email) { mutableStateOf(false) }
    var confirm by remember(data.email) { mutableStateOf(false) }
    fun accept(result: AuthorizationResult?) {
        authorizing = false
        val token = result?.accessToken
        when {
            token.isNullOrBlank() -> message = "Chưa kết nối Classroom."
            !hasClassroomScopes(result?.grantedScopes.orEmpty()) -> message = "Cần cấp cả quyền xem lớp và xem bài tập."
            else -> model.connectClassroom(token)
        }
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) {
        accept(runCatching { Identity.getAuthorizationClient(context).getAuthorizationResultFromIntent(it.data) }.getOrNull())
    }
    fun failed() {
        authorizing = false
        message = PLAY_ERROR
    }
    fun authorize() {
        authorizing = true
        message = ""
        runCatching {
            Identity.getAuthorizationClient(context).authorize(classroomRequest(data.email))
                .addOnSuccessListener { grant ->
                    val pending = grant.pendingIntent
                    if (pending != null && shouldLaunchConsent(true, grant.hasResolution())) {
                        runCatching { launcher.launch(IntentSenderRequest.Builder(pending).build()) }.onFailure { failed() }
                    } else accept(grant)
                }.addOnFailureListener { failed() }
        }.onFailure { failed() }
    }
    SectionHeader("Google Classroom")
    Group {
        if (connected) {
            GroupRow(data.email, if (data.at == 0L) "Chưa cập nhật" else "Cập nhật ${clockText(data.at)} ngày ${dateText(data.at)}")
            Hairline(start = Gutter)
            GroupRow("Quản lý lớp", "Đang theo dõi ${data.classes.count { it.follow }} / ${data.classes.size} lớp",
                onClick = { manage = true }, chevron = true)
            Hairline(start = Gutter)
        }
        if (authorizing || ui.classroomBusy) {
            GroupRow(if (authorizing) "Đang chờ Google…" else "Đang đồng bộ…")
        } else if (!connected) {
            GroupRow("Kết nối Classroom", "Đọc lớp, bài tập và trạng thái nộp của bạn.", onClick = ::authorize, chevron = true)
        } else {
            GroupRow("Đồng bộ ngay", onClick = { message = ""; model.refreshClassroom() })
            if (data.error.isNotEmpty() || ui.classroomError.isNotEmpty()) {
                Hairline(start = Gutter)
                GroupRow("Kết nối lại", onClick = ::authorize)
            }
        }
        if (connected && !authorizing) {
            Hairline(start = Gutter)
            GroupRow("Ngắt kết nối", onClick = { confirm = true })
        }
        val error = message.ifEmpty { ui.classroomError }.ifEmpty { data.error }
        if (error.isNotEmpty()) {
            Hairline(start = Gutter)
            GroupRow(error, titleColor = MaterialTheme.colorScheme.error)
        }
    }
    if (manage) ManageClasses(ui, model) { manage = false }
    if (confirm) AlertDialog(
        onDismissRequest = { confirm = false },
        title = { Text("Ngắt kết nối Classroom?") },
        text = { Text("Xoá lớp, bài tập, lựa chọn và nhắc hạn Classroom trên máy này. Courses và Google Calendar vẫn giữ nguyên.") },
        confirmButton = { TextButton({ confirm = false; model.disconnectClassroom() }) { Text("Ngắt kết nối") } },
        dismissButton = { TextButton({ confirm = false }) { Text("Huỷ") } },
    )
}

private val modes = mapOf("auto" to "Tự động", "follow" to "Theo dõi", "off" to "Tắt")

@Composable
private fun ManageClasses(ui: UiState, model: LumusModel, dismiss: () -> Unit) {
    var expanded by remember { mutableStateOf<String?>(null) }
    var showOld by remember { mutableStateOf(false) }
    val (old, active) = remember(ui.classroom) {
        ui.classroom.classes.partition {
            !it.follow && (it.group == "Có thể đã kết thúc" || it.group == "Đã kết thúc")
        }
    }
    ChoiceSheet("Quản lý lớp", dismiss) {
        if (active.isEmpty() && old.isEmpty()) item { GroupRow("Chưa có lớp học nào.") }
        if (old.isNotEmpty()) item {
            GroupRow(if (showOld) "Thu gọn lớp cũ" else "Xem ${old.size} lớp cũ", onClick = { showOld = !showOld })
        }
        items(if (showOld) active + old else active, key = { it.id }) { course ->
            GroupRow(course.name, "${modes[course.mode]} · ${course.group}\n${course.reason}",
                onClick = { expanded = if (expanded == course.id) null else course.id }, chevron = true)
            if (expanded == course.id && course.group != "Đã kết thúc") {
                if (ui.classroomBusy) GroupRow("Đang đồng bộ…")
                else modes.forEach { (key, label) ->
                    ChoiceRow(label, key == course.mode) {
                        expanded = null
                        model.classroomMode(course.id, key)
                    }
                }
            }
        }
    }
}

@Composable
fun ClassroomSubjects(classes: List<ClassroomCourse>) {
    val context = LocalContext.current
    var selected by remember { mutableStateOf<String?>(null) }
    SectionHeader("Google Classroom")
    GroupOf(classes) { course ->
        GroupRow(course.name, "${course.work.size} bài · ${course.group}", onClick = { selected = course.id }, chevron = true)
    }
    classes.find { it.id == selected }?.let { course ->
        ChoiceSheet(course.name, { selected = null }) {
            if (course.work.isEmpty()) item { GroupRow("Chưa có bài tập.") }
            items(course.work, key = { it.id.toString() }) { work ->
                val hasLink = work.link.startsWith("https://classroom.google.com/")
                GroupRow(work.title, "${work.status} · ${work.due?.let { dueText(it) } ?: "Không có hạn"}",
                    onClick = if (hasLink) ({ openLink(context, work.link) }) else null, chevron = hasLink)
            }
        }
    }
}
