package io.lumus.android

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.ui.Alignment
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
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

@Composable
private fun Question(text: String) {
    Text(
        text,
        Modifier.padding(horizontal = Edge).padding(top = 4.dp, bottom = 16.dp).semantics { heading() },
        style = MaterialTheme.typography.headlineSmall,
    )
}

/** First run, step 1: one tap on a faculty (and on a programme where it matters) continues. */
@Composable
fun WelcomeScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    var picked by rememberSaveable { mutableStateOf<String?>(null) }
    val faculty = ui.faculties.firstOrNull { it.key == picked }
    BackHandler(enabled = faculty != null) { picked = null }
    FadingColumn(modifier.page(), contentPadding = PaddingValues(bottom = 32.dp)) {
        if (faculty == null) {
            Question("Chào bạn. Bạn học khoa nào?")
            Flat(ui.faculties) { f ->
                GroupRow(
                    f.name,
                    onClick = {
                        if (programsToAsk(f, ui.faculties).isEmpty()) {
                            model.saveChoice(f.key, null, programsOf(f).singleOrNull()?.key, firstRun = true)
                        } else picked = f.key
                    },
                    chevron = true,
                )
            }
            TextButton({ model.startSample() }, Modifier.padding(horizontal = 8.dp, vertical = 12.dp)) {
                Text("Xem thử với dữ liệu mẫu")
            }
        } else {
            Question("Bạn học chương trình nào?")
            Flat(programsToAsk(faculty, ui.faculties)) { p ->
                GroupRow(p.name, onClick = { model.saveChoice(faculty.key, null, p.key, firstRun = true) }, chevron = true)
            }
        }
    }
}

/** First run, step 2: sign in to Courses, or later from Hôm nay. */
@Composable
fun ConnectScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    FadingColumn(modifier.page(), contentPadding = PaddingValues(bottom = 32.dp)) {
        Question("Lấy deadline từ Courses")
        Column(Modifier.padding(horizontal = Edge), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SignInLines(ui, model) { null }
            // A TextButton centres its short label and would leave it indented from the page margin.
            Text(
                "Để sau",
                Modifier.clickable(role = Role.Button) { model.showTab(Tab.TODAY) }.heightIn(min = 48.dp).wrapContentHeight().padding(end = 16.dp),
                style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary,
            )
            Muted("Bạn đăng nhập trên trang của trường. Lumus không lưu mật khẩu, chỉ lưu mã truy cập Courses cấp, được mã hoá trên máy.")
            Muted("Bài tập và hạn nộp tải về được lưu trong vùng riêng của Lumus trên máy này.")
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

/** Stays under the top bar while the screens show made-up data. */
@Composable
fun SampleBar(model: LumusModel) {
    Column {
        Row(
            Modifier.fillMaxWidth()
                .background(MaterialTheme.colorScheme.primaryContainer)
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
                .padding(start = Gutter, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                "Đang xem dữ liệu mẫu", Modifier.weight(1f), style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onPrimaryContainer,
            )
            LButton("Thoát", model::exitSample, kind = Kind.Quiet)
        }
        Hairline()
    }
}
