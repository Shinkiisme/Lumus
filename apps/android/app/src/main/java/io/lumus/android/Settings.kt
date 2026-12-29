package io.lumus.android

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import uniffi.lumus_core.AlertMode
import uniffi.lumus_core.AlertSettings
import uniffi.lumus_core.alertPreset

internal val AlertMode.label get() = when (this) {
    AlertMode.MINIMAL -> "Tối giản"
    AlertMode.BALANCED -> "Cân bằng"
    AlertMode.FULL -> "Đầy đủ"
}

internal val AlertMode.covers get() = when (this) {
    AlertMode.MINIMAL -> "Deadline và lịch thi, nhắc trước một ngày"
    AlertMode.BALANCED -> "Thêm diễn đàn, tài liệu môn học, tin học vụ, học bổng, học phí"
    AlertMode.FULL -> "Mọi loại tin, nhắc sớm và nhiều lần hơn"
}

/** Whether [settings] is still what [preset] would make of it. Quiet hours and keywords are not part of a mode. */
internal fun sameAlerts(settings: AlertSettings, preset: AlertSettings) =
    settings.flags.toSet() == preset.flags.toSet() &&
        settings.taskHours.toSet() == preset.taskHours.toSet() &&
        settings.examHours.toSet() == preset.examHours.toSet()

/** The mode the settings match, or null once a type has been changed by hand. */
@Composable
internal fun alertModeOf(settings: AlertSettings): AlertMode? =
    remember(settings) { AlertMode.entries.firstOrNull { sameAlerts(settings, alertPreset(settings, it)) } }

@Composable
internal fun Setting(iconName: String, title: String, value: String?, onClick: () -> Unit) {
    val stacked = LocalDensity.current.fontScale > 1.1f || (value?.length ?: 0) + title.length > 32
    Row(Modifier.fillMaxWidth().rowGround().clickable(onClick = onClick).heightIn(min = 58.dp)
        .padding(horizontal = RowPad, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(icon(iconName), null, Modifier.size(23.dp))
        Column(Modifier.weight(1f).padding(start = 16.dp, end = 6.dp)) {
            Text(title, style = lumusStyle(16.5f, 1.4f, -.014f, FontWeight.Medium))
            if (stacked && value != null) Muted(value)
        }
        if (!stacked && value != null) Muted(value)
        Icon(icon("right"), null, Modifier.padding(start = 10.dp).size(18.dp), tint = lumus.ink3)
    }
}

@Composable
fun SettingsScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val faculty = ui.faculties.firstOrNull { it.key == ui.studies?.faculty }
    val program = faculty?.let { f -> programsOf(f).firstOrNull { it.key == ui.studies?.program } }
    val major = ui.studies?.major?.takeUnless { it.equals(faculty?.name, ignoreCase = true) }
    val app = LocalContext.current.applicationContext as LumusApp
    var themeOpen by remember { mutableStateOf(false) }
    var scaleOpen by remember { mutableStateOf(false) }
    var advanced by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) { model.loadAlerts() }
    val alerts = ui.alerts?.let { s ->
        if ("Enabled" !in s.flags) "Đang tắt" else alertModeOf(s)?.label ?: "Tuỳ chỉnh"
    }

    FadingColumn(modifier.page(), contentPadding = PaddingValues(bottom = 32.dp)) {
        ScreenHeader("Cài đặt")
        Spacer(Modifier.height(14.dp))
        if (!ui.sample) UpdateNotice()
        SectionLine("Tài khoản")
        SyncSettingsSection(ui, model) {
            Setting("cap", "Khoa", listOfNotNull(faculty?.name ?: "Chưa chọn khoa", major, program?.name).joinToString(", ")) {
                model.go(Screen.Setup)
            }

            Spacer(Modifier.height(18.dp))
            SectionLine("Nhắc nhở")
            val settings = ui.alerts
            fun before(flag: String, times: List<Long>?): String? = when {
                settings == null -> null
                !settings.flags.containsAll(listOf("Enabled", if (flag == "Task") "Deadline" else "Exams", "Due$flag")) || times.isNullOrEmpty() -> "Đang tắt"
                else -> times.sorted().joinToString(", ") { "$it giờ" }
            }
            Setting("bell", "Thông báo", alerts) { model.go(Screen.Alerts) }
            Setting("today", "Nhắc trước khi nộp", before("Task", settings?.taskHours)) { model.go(Screen.Alerts) }
            Setting("today", "Nhắc trước giờ thi", before("Exam", settings?.examHours)) { model.go(Screen.Alerts) }
            val quiet = settings?.let {
                if ("Quiet" in it.flags) "%02d:00 đến %02d:00".format(it.quietStart.toInt(), it.quietEnd.toInt()) else "Đang tắt"
            }
            Setting("clock", "Giờ yên lặng", quiet) { model.go(Screen.Alerts) }

            Spacer(Modifier.height(18.dp))
            SectionLine("Giao diện")
            Setting("moon", "Nền tối", app.themeMode.label) { themeOpen = true }
            Box(Modifier.flatInset().padding(end = 8.dp)) {
                GroupRow("Đóm", "Đứng trên vạch thời gian", onClick = { app.showDom(!app.dom) },
                    leading = { Icon(icon("dom"), null) }, switchState = app.dom) {
                    androidx.compose.material3.Switch(app.dom, null)
                }
            }
            Setting("eye", "Cỡ chữ", app.textScale.label) { scaleOpen = true }
            Spacer(Modifier.height(18.dp))
            SectionLine("Khác")
        }
        Rows(
            *listOfNotNull<@Composable () -> Unit>(
                {
                    GroupRow(
                        "Hỏi Lumus", "Tìm trong dữ liệu đã lưu, quét ảnh hoặc văn bản",
                        onClick = { model.go(Screen.Assistant(ask = true)) }, leading = { Icon(icon("assistant"), null) }, chevron = true,
                    )
                },
                if (ui.sample) null else ({ AccountsEntryRow(model) }),
                {
                    GroupRow("Hướng dẫn sử dụng", onClick = { model.go(GuideScreen.Topics) }, leading = { Icon(icon("book"), null) }, chevron = true)
                },
                {
                    GroupRow("Quyền riêng tư và dữ liệu", onClick = { model.go(GuideScreen.Privacy) }, leading = { Icon(icon("shield"), null) }, chevron = true)
                },
                if (ui.sample) null else ({ FeedbackRow { model.notify("Đã gửi góp ý. Cảm ơn bạn!") } }),
                if (ui.sample) null else ({
                    GroupRow("Thử dữ liệu mẫu", "Dữ liệu giả, không đăng nhập", onClick = model::startSample, leading = { Icon(icon("eye"), null) }, chevron = true)
                }),
                if (ui.sample) null else ({
                    GroupRow(
                        "Nâng cao", "Kiểm tra bản mới",
                        onClick = { advanced = !advanced },
                        leading = { Icon(icon("gear"), null) },
                    ) { Icon(icon(if (advanced) "down" else "right"), if (advanced) "Thu gọn" else "Mở rộng") }
                }),
            ).toTypedArray(),
        )
        if (advanced && !ui.sample) UpdateChecks()
    }

    if (themeOpen) ChoiceSheet("Giao diện", { themeOpen = false }) {
        items(ThemeMode.entries, key = { it.name }) { mode ->
            ChoiceRow(mode.label, app.themeMode == mode) {
                themeOpen = false
                app.selectTheme(mode)
            }
        }
    }
    if (scaleOpen) ChoiceSheet("Cỡ chữ", { scaleOpen = false }) {
        items(TextScale.entries, key = { it.name }) { scale ->
            ChoiceRow("${scale.label} (${scale.detail})", app.textScale == scale) {
                scaleOpen = false
                app.selectTextScale(scale)
            }
        }
    }
}

@Composable
private fun Rows(vararg rows: @Composable () -> Unit) = Flat(rows.toList()) { it() }
