package io.lumus.android

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.google.android.gms.auth.api.identity.AuthorizationResult
import com.google.android.gms.auth.api.identity.Identity

enum class SyncSource { COURSES, CLASSROOM, GOOGLE_CALENDAR, PORTAL }

enum class SyncSheetView { CATALOG, COURSES, CLASSROOM, CLASSROOM_CLASSES, GOOGLE_CALENDAR, PORTAL }

data class SyncSourceSummary(
    val source: SyncSource,
    val title: String,
    val description: String,
    val summary: String,
    val icon: String,
    val connected: Boolean,
    val visibleInCard: Boolean,
    val alert: Boolean,
    val available: Boolean,
)

internal fun syncSummaries(ui: UiState): List<SyncSourceSummary> {
    val activeSites = ui.sites.filter { it.signedIn && it.enabled }
    val coursesConnected = activeSites.isNotEmpty()
    val coursesConnecting = ui.connectingSites.isNotEmpty()
    val coursesSummary = when {
        coursesConnecting -> "Đang kết nối và đồng bộ ở nền…"
        coursesConnected -> activeSites.joinToString(", ") { it.name } + " · Đang đồng bộ"
        else -> "Chưa đăng nhập trang Courses nào"
    }

    val classAvailable = !ui.sample && ui.studies?.ready == true
    val classData = ui.classroom
    val classConnected = classAvailable && classData.email.isNotBlank()
    val classAlert = classAvailable && (ui.classroomError.isNotEmpty() || classData.error.isNotEmpty())
    val classVisible = classAvailable && (classConnected || ui.classroomBusy || classAlert)
    val classSummary = when {
        ui.classroomBusy -> "Đang đồng bộ…"
        classAlert -> ui.classroomError.ifEmpty { classData.error }
        classConnected -> "${classData.email} · ${classData.classes.count { it.follow }}/${classData.classes.size} lớp"
        else -> "Đọc lớp, bài tập và trạng thái nộp"
    }

    val g = ui.google
    val gcalConnected = g.email.isNotBlank()
    val gcalAlert = ui.googleError.isNotEmpty() || g.error.isNotEmpty()
    val gcalVisible = gcalConnected || ui.googleBusy || gcalAlert
    val gcalSummary = when {
        ui.googleBusy -> "Đang đồng bộ…"
        gcalAlert -> ui.googleError.ifEmpty { g.error }
        gcalConnected -> {
            val count = listOf(g.lessons, g.exams, g.deadlines, g.personal).count { it }
            if (g.at > 0L) "$count nhóm · Cập nhật ${clockText(g.at)} ngày ${dateText(g.at)}"
            else g.email
        }
        else -> "Chọn nhóm sự kiện để đồng bộ"
    }

    val portal = ui.portal?.takeIf { it.fetched > 0 }
    val portalConnected = portal != null
    val portalCtda = ui.portal?.ctda == true
    val portalVisible = portalConnected || ui.portalPhase != PortalPhase.Idle || portalCtda
    val portalSummary = when {
        ui.portalPhase != PortalPhase.Idle -> "Đang tải từ Portal…"
        portal != null -> listOfNotNull(
            portal.terms.takeIf { it.isNotEmpty() }?.joinToString(prefix = "HK "),
            "Đã lấy ngày ${dateText(portal.fetched)}",
        ).joinToString(" · ")
        portalCtda -> "Thời khoá biểu CTĐA (PDF)"
        else -> "Mỗi học kỳ lấy một lần"
    }

    return listOf(
        SyncSourceSummary(
            source = SyncSource.COURSES,
            title = "Courses HCMUS",
            description = "Bài tập, môn học, tài liệu và tin diễn đàn",
            summary = coursesSummary,
            icon = "book",
            connected = coursesConnected,
            visibleInCard = coursesConnected || coursesConnecting,
            alert = false,
            available = true,
        ),
        SyncSourceSummary(
            source = SyncSource.CLASSROOM,
            title = "Google Classroom",
            description = "Lớp học, bài tập (kể cả không hạn) và trạng thái nộp",
            summary = classSummary,
            icon = "layers",
            connected = classConnected,
            visibleInCard = classVisible,
            alert = classAlert,
            available = classAvailable,
        ),
        SyncSourceSummary(
            source = SyncSource.GOOGLE_CALENDAR,
            title = "Google Calendar",
            description = "Đồng bộ hai chiều lịch học, lịch thi, hạn nộp và việc riêng",
            summary = gcalSummary,
            icon = "today",
            connected = gcalConnected,
            visibleInCard = gcalVisible,
            alert = gcalAlert,
            available = true,
        ),
        SyncSourceSummary(
            source = SyncSource.PORTAL,
            title = if (portalCtda) "Portal CTĐA · CNTT" else "Portal HCMUS",
            description = "Thời khoá biểu chính thức và lịch thi theo kỳ",
            summary = portalSummary,
            icon = "clock",
            connected = portalConnected,
            visibleInCard = portalVisible,
            alert = false,
            available = true,
        ),
    )
}

internal fun unconnectedSyncCount(summaries: List<SyncSourceSummary>) =
    summaries.count { it.available && !it.connected }

private fun SyncSource.toSheetView() = when (this) {
    SyncSource.COURSES -> SyncSheetView.COURSES
    SyncSource.CLASSROOM -> SyncSheetView.CLASSROOM
    SyncSource.GOOGLE_CALENDAR -> SyncSheetView.GOOGLE_CALENDAR
    SyncSource.PORTAL -> SyncSheetView.PORTAL
}

@Composable
fun SyncSettingsSection(ui: UiState, model: LumusModel, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val summaries = remember(ui) { syncSummaries(ui) }
    val visible = summaries.filter { it.visibleInCard }
    val unconnected = unconnectedSyncCount(summaries)

    var sheetView by remember { mutableStateOf<SyncSheetView?>(null) }
    var classroomAuthorizing by remember { mutableStateOf(false) }
    var classroomMessage by remember { mutableStateOf("") }
    var classroomConfirmDisconnect by remember(ui.classroom.email) { mutableStateOf(false) }
    var classroomExpanded by remember(ui.classroom.email) { mutableStateOf<String?>(null) }
    var classroomShowOld by remember(ui.classroom.email) { mutableStateOf(false) }
    var googleMessage by remember { mutableStateOf("") }

    LaunchedEffect(ui.classroom.email) {
        if (ui.classroom.email.isBlank() &&
            (sheetView == SyncSheetView.CLASSROOM || sheetView == SyncSheetView.CLASSROOM_CLASSES)
        ) {
            sheetView = SyncSheetView.CATALOG
        }
    }

    fun acceptClassroom(result: AuthorizationResult?) {
        classroomAuthorizing = false
        val token = result?.accessToken
        when {
            token.isNullOrBlank() -> classroomMessage = "Chưa kết nối Classroom."
            !hasClassroomScopes(result.grantedScopes.orEmpty()) ->
                classroomMessage = "Cần cấp cả quyền xem lớp và xem bài tập."
            else -> model.connectClassroom(token)
        }
    }
    val classroomLauncher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) {
        acceptClassroom(
            runCatching { Identity.getAuthorizationClient(context).getAuthorizationResultFromIntent(it.data) }.getOrNull(),
        )
    }
    fun authorizeClassroom() {
        val playError = "Không kết nối được Google. Kiểm tra mạng và Dịch vụ Google Play."
        classroomAuthorizing = true
        classroomMessage = ""
        runCatching {
            Identity.getAuthorizationClient(context).authorize(classroomRequest(ui.classroom.email))
                .addOnSuccessListener { grant ->
                    val pending = grant.pendingIntent
                    if (pending != null && shouldLaunchConsent(true, grant.hasResolution())) {
                        runCatching { classroomLauncher.launch(IntentSenderRequest.Builder(pending).build()) }
                            .onFailure { classroomAuthorizing = false; classroomMessage = playError }
                    } else acceptClassroom(grant)
                }.addOnFailureListener { classroomAuthorizing = false; classroomMessage = playError }
        }.onFailure { classroomAuthorizing = false; classroomMessage = playError }
    }

    fun acceptGoogle(result: AuthorizationResult?) {
        val token = result?.accessToken
        val scopes = result?.grantedScopes.orEmpty()
        when {
            token.isNullOrBlank() -> googleMessage = "Chưa cấp quyền Google Calendar."
            GOOGLE_CAL_AUTH + "app.created" !in scopes || GOOGLE_CAL_AUTH + "calendarlist.readonly" !in scopes ->
                googleMessage = "Cần quyền xem danh sách lịch và quản lý lịch Lumus."
            else -> model.google("connect", token)
        }
    }
    val googleLauncher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) {
        acceptGoogle(
            runCatching { Identity.getAuthorizationClient(context).getAuthorizationResultFromIntent(it.data) }.getOrNull(),
        )
    }
    fun authorizeGoogle() {
        googleMessage = ""
        val failed = "Không thể kết nối. Kiểm tra Dịch vụ Google Play và cấu hình OAuth của bản cài."
        runCatching {
            Identity.getAuthorizationClient(context).authorize(googleCalendarAuthRequest())
                .addOnSuccessListener { r ->
                    val pending = r.pendingIntent
                    if (pending == null) acceptGoogle(r)
                    else runCatching { googleLauncher.launch(IntentSenderRequest.Builder(pending).build()) }
                        .onFailure { googleMessage = failed }
                }.addOnFailureListener { googleMessage = failed }
        }.onFailure { googleMessage = failed }
    }

    SectionHeader("Đồng bộ")
    Group(modifier) {
        if (visible.isEmpty()) {
            GroupRow(
                "Chưa kết nối nguồn nào",
                "Chạm “Thêm nguồn” để kết nối Courses, Classroom, Calendar hoặc Portal.",
            )
        } else {
            visible.forEachIndexed { index, s ->
                if (index > 0) Hairline(start = Gutter)
                GroupRow(
                    s.title,
                    s.summary,
                    onClick = { sheetView = s.source.toSheetView() },
                    leading = {
                        Icon(
                            icon(s.icon), null,
                            tint = if (s.alert) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    },
                    titleColor = if (s.alert) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface,
                    chevron = true,
                )
            }
        }
        Hairline(start = Gutter)
        val addLabel = if (unconnected > 0) "Thêm nguồn ($unconnected)" else "Thêm nguồn"
        GroupRow(
            addLabel,
            onClick = { sheetView = SyncSheetView.CATALOG },
            leading = { Icon(icon("plus"), null, tint = MaterialTheme.colorScheme.primary) },
            titleColor = MaterialTheme.colorScheme.primary,
            chevron = true,
        )
    }

    val activeView = sheetView
    if (activeView != null) {
        val title = when (activeView) {
            SyncSheetView.CATALOG -> "Thêm nguồn đồng bộ"
            SyncSheetView.COURSES -> "Courses HCMUS"
            SyncSheetView.CLASSROOM -> "Google Classroom"
            SyncSheetView.CLASSROOM_CLASSES -> "Quản lý lớp"
            SyncSheetView.GOOGLE_CALENDAR -> "Google Calendar"
            SyncSheetView.PORTAL -> if (ui.portal?.ctda == true) "Portal CTĐA · CNTT" else "Portal HCMUS"
        }
        ChoiceSheet(title, { sheetView = null }) {
            if (activeView != SyncSheetView.CATALOG) {
                val backTarget = if (activeView == SyncSheetView.CLASSROOM_CLASSES) SyncSheetView.CLASSROOM else SyncSheetView.CATALOG
                val backLabel = if (activeView == SyncSheetView.CLASSROOM_CLASSES) "Google Classroom" else "Tất cả nguồn"
                item("sync-back") {
                    GroupRow(
                        backLabel,
                        onClick = { sheetView = backTarget },
                        leading = { Icon(icon("left"), null, tint = MaterialTheme.colorScheme.primary) },
                        titleColor = MaterialTheme.colorScheme.primary,
                    )
                }
            }
            when (activeView) {
                SyncSheetView.CATALOG -> {
                    val study = summaries.filter { it.available && (it.source == SyncSource.COURSES || it.source == SyncSource.CLASSROOM) }
                    val schedule = summaries.filter { it.available && (it.source == SyncSource.GOOGLE_CALENDAR || it.source == SyncSource.PORTAL) }
                    if (study.isNotEmpty()) {
                        item("grp-study-h") { SectionHeader("Học tập") }
                        item("grp-study") {
                            GroupOf(study) { s ->
                                GroupRow(
                                    s.title,
                                    s.description,
                                    onClick = { sheetView = s.source.toSheetView() },
                                    leading = { Icon(icon(s.icon), null) },
                                    chevron = true,
                                ) {
                                    Text(
                                        if (s.connected) "Đã kết nối" else "Kết nối",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = if (s.connected) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.primary,
                                        modifier = Modifier.padding(end = 4.dp),
                                    )
                                }
                            }
                        }
                    }
                    if (schedule.isNotEmpty()) {
                        item("grp-schedule-h") { SectionHeader("Lịch & Trường") }
                        item("grp-schedule") {
                            GroupOf(schedule) { s ->
                                GroupRow(
                                    s.title,
                                    s.description,
                                    onClick = { sheetView = s.source.toSheetView() },
                                    leading = { Icon(icon(s.icon), null) },
                                    chevron = true,
                                ) {
                                    Text(
                                        if (s.connected) "Đã kết nối" else "Kết nối",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = if (s.connected) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.primary,
                                        modifier = Modifier.padding(end = 4.dp),
                                    )
                                }
                            }
                        }
                    }
                }
                SyncSheetView.COURSES -> item("courses-list") {
                    GroupOf(ui.sites) { site ->
                        val connecting = site.key in ui.connectingSites
                        GroupRow(site.name, sub = siteStatusSubtitle(site.signedIn, site.enabled, connecting)) {
                            Row(
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                when {
                                    connecting -> LButton("Đang đồng bộ…", {}, kind = Kind.Quiet, enabled = false)
                                    site.signedIn -> LButton("Đăng xuất", { model.signOut(site) }, kind = Kind.Quiet)
                                    site.enabled -> LButton("Đăng nhập", { sheetView = null; model.startLogin(site) }, kind = Kind.Tint)
                                }
                                Switch(
                                    checked = site.enabled,
                                    onCheckedChange = { model.setSiteEnabled(site, it) },
                                    enabled = !connecting,
                                    modifier = Modifier.semantics {
                                        contentDescription = "Đồng bộ Courses ${site.name}"
                                    },
                                )
                            }
                        }
                    }
                }
                SyncSheetView.CLASSROOM -> classroomSyncItems(
                    ui = ui,
                    model = model,
                    authorizing = classroomAuthorizing,
                    message = classroomMessage,
                    onAuthorize = ::authorizeClassroom,
                    onClearMessage = { classroomMessage = "" },
                    onManageClasses = { sheetView = SyncSheetView.CLASSROOM_CLASSES },
                    onAskDisconnect = { classroomConfirmDisconnect = true },
                )
                SyncSheetView.CLASSROOM_CLASSES -> classroomClassesItems(
                    ui = ui,
                    model = model,
                    expanded = classroomExpanded,
                    showOld = classroomShowOld,
                    onExpand = { classroomExpanded = it },
                    onToggleOld = { classroomShowOld = !classroomShowOld },
                )
                SyncSheetView.GOOGLE_CALENDAR -> googleCalendarSyncItems(
                    ui = ui,
                    model = model,
                    message = googleMessage,
                    onAuthorize = ::authorizeGoogle,
                )
                SyncSheetView.PORTAL -> item("portal-card") {
                    val portal = ui.portal?.takeIf { it.fetched > 0 }
                    val ctda = ui.portal?.ctda == true
                    Group {
                        if (ctda) {
                            GroupRow(
                                "Thời khoá biểu CTĐA",
                                "Thời khoá biểu (PDF), lịch thi chi tiết và kế hoạch năm học lấy từ ctda.hcmus.edu.vn.",
                                onClick = { model.timetableDocument { openFile(context, it, model::notify) } },
                            ) {
                                LButton(
                                    if (ui.pdfLoading) "Đang tải…" else "TKB (PDF)",
                                    { model.timetableDocument { openFile(context, it, model::notify) } },
                                    kind = Kind.Tint,
                                )
                            }
                            Hairline(start = Gutter)
                        }
                        GroupRow(
                            if (portal == null) "Thời khoá biểu" else "Xem thời khoá biểu",
                            if (portal == null) "Mỗi học kỳ lấy một lần" else
                                listOfNotNull(
                                    portal.terms.takeIf { it.isNotEmpty() }?.joinToString(prefix = "HK "),
                                    "Đã lấy ngày ${dateText(portal.fetched)}",
                                ).joinToString("\n"),
                            onClick = if (portal != null) ({ sheetView = null; model.openWeek() }) else null,
                        ) {
                            if (ui.portalPhase == PortalPhase.Idle) {
                                LButton(
                                    if (portal == null) "Lấy từ Portal" else "Lấy lại",
                                    { sheetView = null; model.startPortal() },
                                    kind = Kind.Tint,
                                )
                            } else {
                                Muted("Đang tải…", Modifier.padding(end = 8.dp), small = true)
                            }
                        }
                    }
                }
            }
        }
    }

    if (classroomConfirmDisconnect) AlertDialog(
        onDismissRequest = { classroomConfirmDisconnect = false },
        title = { Text("Ngắt kết nối Classroom?") },
        text = { Text("Xoá lớp, bài tập, lựa chọn và nhắc hạn Classroom trên máy này. Courses và Google Calendar vẫn giữ nguyên.") },
        confirmButton = {
            TextButton({
                classroomConfirmDisconnect = false
                model.disconnectClassroom()
            }) { Text("Ngắt kết nối") }
        },
        dismissButton = { TextButton({ classroomConfirmDisconnect = false }) { Text("Huỷ") } },
    )
}
