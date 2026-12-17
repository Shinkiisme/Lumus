package io.lumus.android

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import java.util.concurrent.TimeUnit

data class Transfer(val subject: String, val index: UInt, val bytes: ULong, val total: ULong)

class LumusApp : Application() {
    val progress = kotlinx.coroutines.flow.MutableStateFlow<Transfer?>(null)
    private val preferences by lazy { getSharedPreferences("appearance", MODE_PRIVATE) }
    var lastTab: Tab
        get() = restoredTab(preferences.getString("lastTab", null))
        set(value) { preferences.edit().putString("lastTab", value.name).apply() }

    var introSeen: Boolean
        get() = preferences.getBoolean("introSeen", false)
        set(value) { preferences.edit().putBoolean("introSeen", value).apply() }

    var deadlineGrouped: Boolean
        get() = preferences.getBoolean("deadlineGrouped", false)
        set(value) { preferences.edit().putBoolean("deadlineGrouped", value).apply() }

    var deadlineStatus: StatusFilter?
        get() = StatusFilter.entries.find { it.name == preferences.getString("deadlineStatus", null) }
        set(value) { preferences.edit().putString("deadlineStatus", value?.name).apply() }

    val updates by lazy { UpdateChecker(this) }

    var themeMode by mutableStateOf(ThemeMode.System)
        private set

    fun selectTheme(mode: ThemeMode) {
        themeMode = mode
        preferences.edit().putString("theme", mode.name).apply()
    }

    override fun onCreate() {
        super.onCreate()
        val saved = preferences.getString("theme", null)
        themeMode = ThemeMode.entries.find { it.name == saved } ?: ThemeMode.System
        // The core keeps the same files as the desktop app: settings in config, caches and history in data.
        uniffi.lumus_core.`init`(
            filesDir.resolve("config").path,
            filesDir.resolve("data").path,
            AndroidHost(this),
        )
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, getString(R.string.channel_reminders), NotificationManager.IMPORTANCE_HIGH),
        )
        // Android runs periodic work at most every 15 minutes; the core decides when Courses is asked.
        val work = PeriodicWorkRequestBuilder<ReminderWorker>(15, TimeUnit.MINUTES)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        WorkManager.getInstance(this)
            .enqueueUniquePeriodicWork("reminders", ExistingPeriodicWorkPolicy.KEEP, work)
        // Alarms do not survive a reboot or an update; the periodic pass also re-arms it.
        Thread { ReminderAlarm.schedule(this) }.start()
    }

    companion object {
        const val CHANNEL = "reminders"
    }
}

fun restoredTab(name: String?): Tab = Tab.entries.firstOrNull { it.name == name } ?: Tab.TODAY
