package io.lumus.android

import androidx.compose.ui.draw.clip
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.clickable
import androidx.compose.ui.Alignment
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import uniffi.lumus_core.FacultyInfo
import uniffi.lumus_core.MajorInfo
import uniffi.lumus_core.ProgramInfo

internal fun programsOf(faculty: FacultyInfo): List<ProgramInfo> =
    faculty.majors.flatMap { it.programs }.distinctBy { it.key }

/** The programmes the first run asks about; empty when the faculty alone says which Courses site it is. */
internal fun programsToAsk(faculty: FacultyInfo, faculties: List<FacultyInfo>): List<ProgramInfo> =
    programsOf(faculty).takeIf { it.size > 1 && needsProgram(faculty, faculties, it) }.orEmpty()

/** The majors to ask about before the curriculum can be opened; empty once it is settled. */
internal fun majorsToAsk(faculty: FacultyInfo?, major: String?): List<MajorInfo> =
    faculty?.majors?.takeIf { it.size > 1 && major == null }.orEmpty()

/** Course blocks use the same paper, ink and hatching as the student's own timetable. */
@Composable
private fun TimetableWall() {
    val sheet = lumus.sheet
    Box(Modifier.fillMaxWidth().height(320.dp).clipToBounds().clearAndSetSemantics {}) {
        CappedFontScale(1f) {
            Box(Modifier.fillMaxSize().offset((-52).dp, (-30).dp).graphicsLayer {
                transformOrigin = TransformOrigin(0f, 0f)
                rotationZ = -9f
            }) {
                val order = listOf(2, 0, 6, 1, 4, 5, 3, 7)
                val rooms = listOf("B11", "E202", "E301", "C23", "D104", "C32", "C31", "F204")
                val short = listOf(setOf(1, 3), setOf(0, 4), setOf(2, 5))
                repeat(5) { col ->
                    var y = -(col * 67 % 110)
                    repeat(6) { row ->
                        val i = (col * 20 + row * 3) % 8
                        val h = if (row in short[col % 3]) 78 else 115
                        if (y < 465) CourseBlock(order[i], BlockKind.Normal, 18.dp, Hatch(.6f, .66f),
                            Modifier.offset((col * 168).dp, y.dp).size(158.dp, h.dp)) {
                            Column(Modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalArrangement = Arrangement.SpaceBetween) {
                                Text(sampleCourses[order[i]], style = lumusStyle(16f, 1.24f, -.024f, FontWeight.SemiBold),
                                    maxLines = if (h < 108) 1 else 2, overflow = TextOverflow.Ellipsis)
                                Text(rooms[i], style = lumusStyle(26f, 1.2f, -.035f, FontWeight.SemiBold))
                            }
                        }
                        y += h + 10
                    }
                }
            }
        }
        Box(Modifier.align(Alignment.TopCenter).fillMaxWidth()
            .background(Brush.verticalGradient(listOf(sheet, sheet.copy(alpha = .96f), sheet.copy(alpha = 0f))))
            .statusBarsPadding().height(36.dp))
        Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(96.dp)
            .background(Brush.verticalGradient(listOf(sheet.copy(alpha = 0f), sheet))))
    }
}

@Composable
private fun FirstTitle(text: String, size: Float) {
    Text(wide(text, -.03f, .09f), Modifier.padding(top = 4.dp).semantics { heading() },
        style = lumusStyle(size, 1.2f, -.03f, FontWeight.SemiBold))
}

@Composable
fun WelcomeScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    var picked by rememberSaveable { mutableStateOf<String?>(null) }
    val faculty = ui.faculties.firstOrNull { it.key == picked }
    BackHandler(enabled = faculty != null) { picked = null }
    Column(modifier.page()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            TimetableWall()
            Column(Modifier.padding(horizontal = Edge)) {
                FirstTitle("Hôm nay học gì?\nTối nay nộp gì?", 33f)
                Text(if (faculty != null) "Bạn học chương trình nào?" else "Bạn học khoa nào?",
                    Modifier.padding(top = 22.dp, bottom = 2.dp), style = lumusStyle(18f, 1.4f, -.02f, FontWeight.SemiBold))
                @Composable fun option(name: String, first: Boolean, select: () -> Unit) {
                    if (!first) Hairline()
                    Row(Modifier.fillMaxWidth().rowBleed().clickable(role = Role.Button, onClick = select).heightIn(min = 54.dp)
                        .padding(horizontal = RowPad, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(name, Modifier.weight(1f), style = lumusStyle(16.5f, 1.4f, -.015f, FontWeight.Medium))
                        Icon(icon("right"), null, Modifier.size(19.dp), tint = lumus.ink3)
                    }
                }
                if (faculty == null) {
                    ui.faculties.forEachIndexed { index, f ->
                        option(f.name, index == 0) {
                            if (programsToAsk(f, ui.faculties).isEmpty()) model.saveChoice(f.key, null, programsOf(f).singleOrNull()?.key, firstRun = true)
                            else picked = f.key
                        }
                    }
                } else {
                    programsToAsk(faculty, ui.faculties).forEachIndexed { index, p ->
                        option(p.name, index == 0) { model.saveChoice(faculty.key, null, p.key, firstRun = true) }
                    }
                }
            }
        }
        if (faculty == null) Text("Xem thử trước", Modifier.rowGround().padding(bottom = 8.dp)
            .clip(CircleShape).clickable(role = Role.Button, onClick = model::startSample).padding(horizontal = RowPad).heightIn(min = 48.dp).wrapContentHeight(),
            color = lumus.blue, style = lumusStyle(16f, 1.4f, -.01f, FontWeight.SemiBold))
    }
}

@Composable
fun ConnectScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val sites = pendingSignInSites(ui.sites)
    Box(modifier.page()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            TimetableWall()
            Column(Modifier.padding(horizontal = Edge)) {
                FirstTitle("Lấy lịch học và\ndeadline từ Courses", 32f)
                Spacer(Modifier.height(24.dp))
                @Composable fun benefit(iconName: String, name: String, detail: String) {
                    Row(Modifier.padding(bottom = 18.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                        Icon(icon(iconName), null, Modifier.size(24.dp), tint = lumus.blue)
                        Column {
                            Text(name, style = lumusStyle(16.5f, 1.4f, -.02f, FontWeight.SemiBold))
                            Muted(detail)
                        }
                    }
                }
                benefit("today", "Lịch học và phòng", "Tự cập nhật khi lớp đổi phòng hay học bù")
                benefit("hourglass", "Deadline", "Nhắc bạn trước giờ nộp")
                benefit("shield", "Riêng tư", "Bạn đăng nhập trên trang của trường. Lumus không lưu mật khẩu.")
            }
            Spacer(Modifier.weight(1f))
            Column(Modifier.padding(horizontal = Edge, vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                sites.forEachIndexed { i, site ->
                    val connecting = site.key in ui.connectingSites
                    val label = if (sites.size > 1) "Đăng nhập Courses ${site.name}" else "Đăng nhập Courses"
                    Pill(if (connecting) "Đang đồng bộ…" else label, { model.startLogin(site) },
                        Modifier.fillMaxWidth(), primary = i == 0, enabled = !connecting)
                }
                Pill(if (sites.isEmpty()) "Tiếp tục" else "Để sau", { model.showTab(Tab.TODAY) },
                    Modifier.fillMaxWidth(), primary = sites.isEmpty(), height = 50.dp, bare = lumus.ink2.takeIf { sites.isNotEmpty() })
            }
        }
        Box(Modifier.statusBarsPadding().padding(start = 12.dp).background(lumus.sheet, CircleShape)) {
            HeaderAction("left", "Quay lại") { model.goBack() }
        }
    }
}

internal fun missingPermission(context: Context) = Build.VERSION.SDK_INT >= 33 &&
    ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED

internal fun offerReminder(sample: Boolean, deadlines: Int, granted: Boolean, answered: Boolean) =
    !sample && deadlines > 0 && !granted && !answered

/** Asked once, when there is something to be reminded of; only Bật nhắc opens the system dialog. */
@Composable
fun ReminderOffer(ui: UiState, model: LumusModel, modifier: Modifier = Modifier) {
    if (Build.VERSION.SDK_INT < 33) return
    val context = LocalContext.current
    val app = context.applicationContext as LumusApp
    var answered by remember { mutableStateOf(app.reminderAnswered) }
    var granted by remember { mutableStateOf(!missingPermission(context)) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        granted = it
        if (!it) model.notify("Bạn có thể bật nhắc trong Cài đặt → Thông báo.")
    }
    fun answer() {
        app.reminderAnswered = true
        answered = true
    }
    if (!offerReminder(ui.sample, ui.agenda?.items?.size ?: 0, granted, answered)) return
    Column(modifier) {
        Text("Nhắc bạn trước hạn một ngày?", style = MaterialTheme.typography.titleMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            LButton("Bật nhắc", { answer(); launcher.launch(Manifest.permission.POST_NOTIFICATIONS) }, kind = Kind.Tint)
            TextButton({ answer() }, Modifier.padding(top = 2.dp)) { Text("Không") }
        }
    }
}

@Composable
fun SampleBar(model: LumusModel) {
    Row(
        Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
            .page().padding(start = Edge, end = Edge - 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("Đang xem dữ liệu mẫu", Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = lumus.ink2)
        Text(
            "Thoát", Modifier.clip(CircleShape).clickable(role = Role.Button, onClick = model::exitSample)
                .heightIn(min = 40.dp).wrapContentHeight().padding(horizontal = 10.dp),
            style = MaterialTheme.typography.titleSmall, color = lumus.blue,
        )
    }
}
