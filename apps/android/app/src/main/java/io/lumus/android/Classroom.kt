package io.lumus.android

import android.accounts.Account
import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.lazy.LazyListScope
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
    // Materials or posts could not be read for lack of a permission.
    val missing: Boolean = false,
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
        }, data.optBoolean("missing"))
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

// Optional: without them classes, coursework and reminders work as before.
private val MATERIALS = SCOPE + "courseworkmaterials.readonly"
private val ANNOUNCEMENTS = SCOPE + "announcements.readonly"

internal fun classroomRequest(email: String, optional: List<String> = listOf(MATERIALS, ANNOUNCEMENTS)) =
    AuthorizationRequest.builder()
        .setRequestedScopes((listOf("openid", "email", SCOPE + "courses.readonly",
            SCOPE + "coursework.me.readonly") + optional).map(::Scope))
        // Keep what was granted to Calendar out of the Classroom token.
        .setOptOutIncludingGrantedScopes(true)
        .apply { if (email.isNotBlank()) setAccount(Account(email, "com.google")) }
        .build()

// A silent request naming a permission the student did not give returns no token, so ask with less.
private val silentAttempts = listOf(
    listOf(MATERIALS, ANNOUNCEMENTS), listOf(MATERIALS), listOf(ANNOUNCEMENTS), emptyList(),
)

// `authorize` gives the token and granted scopes, or null when Google could not be asked.
// Returns the token to use, "" when the student has to connect again, null when not asked.
internal fun silentClassroomToken(authorize: (List<String>) -> Pair<String?, List<String>>?): String? {
    for (optional in silentAttempts) {
        val (token, scopes) = authorize(optional) ?: return null
        if (!token.isNullOrBlank() && hasClassroomScopes(scopes)) return token
    }
    return ""
}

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
    val client = Identity.getAuthorizationClient(context)
    val token = silentClassroomToken { optional ->
        runCatching {
            Tasks.await(client.authorize(classroomRequest(email, optional)), 25, TimeUnit.SECONDS)
        }.getOrNull()?.let { it.accessToken to it.grantedScopes.orEmpty() }
    }
    if (token.isNullOrEmpty()) {
        if (JSONObject(classroomData()).getString("email") == email) {
            classroomFail(if (token == null) PLAY_ERROR else RECONNECT)
        }
        return
    }
    if (JSONObject(classroomData()).getString("email") == email) classroomSync(token, false)
}

internal fun LazyListScope.classroomSyncItems(
    ui: UiState,
    model: LumusModel,
    authorizing: Boolean,
    message: String,
    onAuthorize: () -> Unit,
    onClearMessage: () -> Unit,
    onManageClasses: () -> Unit,
    onAskDisconnect: () -> Unit,
) {
    val data = ui.classroom
    val connected = data.email.isNotBlank()
    item("classroom-card") {
        Group {
            if (connected) {
                GroupRow(
                    data.email,
                    if (data.at == 0L) "Chưa cập nhật" else "Cập nhật ${clockText(data.at)} ngày ${dateText(data.at)}",
                )
                Hairline(start = Gutter)
                GroupRow(
                    "Quản lý lớp",
                    "Đang theo dõi ${data.classes.count { it.follow }} / ${data.classes.size} lớp",
                    onClick = onManageClasses,
                    chevron = true,
                )
                Hairline(start = Gutter)
            }
            if (connected && data.missing && !authorizing && !ui.classroomBusy) {
                GroupRow("Chưa có quyền xem tài liệu và bài đăng của lớp.")
                GroupRow("Cấp thêm quyền", onClick = onAuthorize)
                Hairline(start = Gutter)
            }
            if (authorizing || ui.classroomBusy) {
                GroupRow(if (authorizing) "Đang chờ Google…" else "Đang đồng bộ…")
            } else if (!connected) {
                GroupRow(
                    "Kết nối Classroom",
                    "Đọc lớp, bài tập và trạng thái nộp của bạn.",
                    onClick = onAuthorize,
                    chevron = true,
                )
            } else {
                GroupRow("Đồng bộ ngay", onClick = { onClearMessage(); model.refreshClassroom() })
                if (data.error.isNotEmpty() || ui.classroomError.isNotEmpty()) {
                    Hairline(start = Gutter)
                    GroupRow("Kết nối lại", onClick = onAuthorize)
                }
            }
            if (connected && !authorizing) {
                Hairline(start = Gutter)
                GroupRow("Ngắt kết nối", onClick = onAskDisconnect)
            }
            val error = message.ifEmpty { ui.classroomError }.ifEmpty { data.error }
            if (error.isNotEmpty()) {
                Hairline(start = Gutter)
                GroupRow(error, titleColor = MaterialTheme.colorScheme.error)
            }
        }
    }
}

private val modes = mapOf("auto" to "Tự động", "follow" to "Theo dõi", "off" to "Tắt")

internal fun LazyListScope.classroomClassesItems(
    ui: UiState,
    model: LumusModel,
    expanded: String?,
    showOld: Boolean,
    onExpand: (String?) -> Unit,
    onToggleOld: () -> Unit,
) {
    val (old, active) = ui.classroom.classes.partition {
        !it.follow && (it.group == "Có thể đã kết thúc" || it.group == "Đã kết thúc")
    }
    if (active.isEmpty() && old.isEmpty()) item("cls-empty") { GroupRow("Chưa có lớp học nào.") }
    if (old.isNotEmpty()) item("cls-old-toggle") {
        GroupRow(if (showOld) "Thu gọn lớp cũ" else "Xem ${old.size} lớp cũ", onClick = onToggleOld)
    }
    items(if (showOld) active + old else active, key = { "cls-${it.id}" }) { course ->
        GroupRow(
            course.name,
            "${modes[course.mode]} · ${course.group}\n${course.reason}",
            onClick = { onExpand(if (expanded == course.id) null else course.id) },
            chevron = true,
        )
        if (expanded == course.id && course.group != "Đã kết thúc") {
            if (ui.classroomBusy) GroupRow("Đang đồng bộ…")
            else modes.forEach { (key, label) ->
                ChoiceRow(label, key == course.mode) {
                    onExpand(null)
                    model.classroomMode(course.id, key)
                }
            }
        }
    }
}
