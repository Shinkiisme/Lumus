package io.lumus.android

import androidx.compose.foundation.layout.PaddingValues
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
    AlertMode.BALANCED -> "Thêm diễn đàn môn học, tin học vụ, học bổng, học phí"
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
        if (!ui.sample) UpdateNotice()

        FlatHeading("Nguồn dữ liệu")
        SyncSettingsSection(ui, model)

        FlatHeading("Của bạn")
        Rows(
            {
                GroupRow(
                    "Hồ sơ học tập",
                    listOfNotNull(faculty?.name ?: "Chưa chọn khoa", major, program?.name).joinToString(", "),
                    onClick = { model.go(Screen.Setup) }, leading = { Icon(icon("cap"), null) }, chevron = true,
                )
            },
            {
                GroupRow(
                    "Thông báo", alerts,
                    onClick = { model.go(Screen.Alerts) }, leading = { Icon(icon("bell"), null) }, chevron = true,
                )
            },
            {
                GroupRow("Giao diện", app.themeMode.label, onClick = { themeOpen = true }, leading = { Icon(icon("moon"), null) }, chevron = true)
            },
            {
                GroupRow("Đóm", "Chú đom đóm đứng trên vạch thời gian", onClick = { app.showDom(!app.dom) }, switchState = app.dom) {
                    androidx.compose.material3.Switch(app.dom, null)
                }
            },
            {
                GroupRow(
                    "Cỡ chữ", "${app.textScale.label} (${app.textScale.detail})",
                    onClick = { scaleOpen = true }, leading = { Icon(icon("type"), null) }, chevron = true,
                )
            },
        )

        FlatHeading("Khác")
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
