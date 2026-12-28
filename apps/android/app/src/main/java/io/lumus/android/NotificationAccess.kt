package io.lumus.android

import android.app.NotificationManager
import android.content.Intent
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.app.NotificationManagerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.alertSettings

enum class NotificationBlock { APP, CHANNEL }

/** What in the system settings stops reminders that are on in Lumus; null when nothing does. */
fun notificationBlock(sample: Boolean, enabled: Boolean, appAllowed: Boolean, channelImportance: Int?): NotificationBlock? =
    when {
        sample || !enabled -> null
        !appAllowed -> NotificationBlock.APP
        channelImportance == NotificationManager.IMPORTANCE_NONE -> NotificationBlock.CHANNEL
        else -> null
    }

/** Looks again on every resume, so it goes away once the student allows notifications. */
@Composable
fun rememberNotificationBlock(ui: UiState): NotificationBlock? {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    var block by remember { mutableStateOf<NotificationBlock?>(null) }
    LaunchedEffect(owner, ui.sample, ui.alerts) {
        owner.lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            val settings = ui.alerts ?: try {
                withContext(Dispatchers.IO) { alertSettings() }
            } catch (_: LumusException) {
                null
            }
            val manager = NotificationManagerCompat.from(context)
            block = notificationBlock(
                ui.sample,
                settings != null && "Enabled" in settings.flags,
                manager.areNotificationsEnabled(),
                manager.getNotificationChannelCompat(LumusApp.CHANNEL)?.importance,
            )
        }
    }
    return block
}

@Composable
fun BlockedNotificationsWarning(ui: UiState, modifier: Modifier = Modifier) {
    rememberNotificationBlock(ui)?.let { NotificationBlockWarning(it, modifier) }
}

@Composable
fun NotificationBlockWarning(blocked: NotificationBlock, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    Column(modifier.padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            if (blocked == NotificationBlock.APP) {
                "Máy đang chặn thông báo của Lumus nên bạn sẽ không nhận được nhắc hạn."
            } else {
                "Máy đang tắt mục nhắc hạn của Lumus nên bạn sẽ không nhận được nhắc hạn."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.error,
        )
        LButton("Mở cài đặt thông báo", {
            val intent = if (blocked == NotificationBlock.APP) {
                Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
            } else {
                Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_CHANNEL_ID, LumusApp.CHANNEL)
            }
            runCatching { context.startActivity(intent.putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)) }
        }, kind = Kind.Tint)
    }
}
