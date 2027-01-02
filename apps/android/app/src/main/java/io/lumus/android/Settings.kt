package io.lumus.android

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.ui.semantics.Role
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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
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
internal fun Setting(iconName: String, title: String, value: String? = null, switch: Boolean? = null, alert: Boolean = false, onClick: () -> Unit) {
    val stacked = LocalDensity.current.fontScale > 1.1f || (value?.length ?: 0) + title.length > 32
    val touch = remember { MutableInteractionSource() }
    val tap = if (switch == null) Modifier.clickable(onClick = onClick)
    else Modifier.toggleable(switch, touch, LocalIndication.current, role = Role.Switch) { onClick() }
    val ink = if (alert) MaterialTheme.colorScheme.error else lumus.ink
    Row(Modifier.fillMaxWidth().rowGround().then(tap).heightIn(min = 52.dp)
        .padding(horizontal = RowPad, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(icon(iconName), null, Modifier.size(23.dp), tint = ink)
        Column(Modifier.weight(1f).padding(start = 16.dp, end = 6.dp)) {
            Text(title, color = ink, style = lumusStyle(16.5f, 1.4f, -.014f, FontWeight.Medium))
            if (stacked && value != null) Muted(value)
        }
        if (!stacked && value != null) Muted(value)
        if (switch != null) Lever(switch, touch = touch)
        else Icon(icon("right"), null, Modifier.padding(start = 10.dp).size(18.dp), tint = lumus.ink3)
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
    var versionOpen by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { model.loadAlerts() }
    val alerts = ui.alerts?.let { s ->
        if ("Enabled" !in s.flags) "Đang tắt" else alertModeOf(s)?.label ?: "Tuỳ chỉnh"
    }

    // The first page has to fit one screen: related settings live one tap further in.
    FadingColumn(modifier.page(), contentPadding = PaddingValues(bottom = 24.dp)) {
        ScreenHeader("Cài đặt")
        Spacer(Modifier.height(8.dp))
        if (!ui.sample) UpdateNotice(Modifier.padding(horizontal = Edge))
        SyncSettingsSection(ui, model) {
            Setting("cap", "Khoa", listOfNotNull(faculty?.name ?: "Chưa chọn khoa", major, program?.name).joinToString(", ")) {
                model.go(Screen.Setup)
            }
        }
        Spacer(Modifier.height(12.dp))
        Setting("bell", "Nhắc nhở và thông báo", alerts) { model.go(Screen.Alerts) }
        Spacer(Modifier.height(12.dp))
        Setting("moon", "Giao diện", app.themeMode.label) { themeOpen = true }
        Setting("eye", "Cỡ chữ", app.textScale.label) { scaleOpen = true }
        Setting("dom", "Đóm", switch = app.dom) { app.showDom(!app.dom) }
        Spacer(Modifier.height(12.dp))
        Setting("book", "Hướng dẫn sử dụng") { model.go(GuideScreen.Topics) }
        if (!ui.sample) {
            FeedbackRow { model.notify("Đã gửi góp ý. Cảm ơn bạn!") }
            val context = LocalContext.current
            val scope = rememberCoroutineScope()
            if (remember { context.errorLog.isFile }) Setting("file", "Nhật ký lỗi") {
                scope.launch {
                    runCatching { context.shareErrorLog() }.onFailure { model.notify("Không mở được nhật ký lỗi.") }
                }
            }
        }
        FlowRow(Modifier.fillMaxWidth().padding(horizontal = Edge - RowPad, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            LButton("Quyền riêng tư", { model.go(GuideScreen.Privacy) }, kind = Kind.Quiet)
            if (!ui.sample) {
                LButton("Dữ liệu trên máy", { model.go(Screen.Accounts) }, kind = Kind.Quiet)
                LButton("Bản ${app.updates.current}", { versionOpen = true }, kind = Kind.Quiet)
            }
        }
    }

    if (versionOpen) ChoiceSheet("Phiên bản", { versionOpen = false }) {
        item("updates") {
            UpdateNotice()
            UpdateChecks()
        }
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
