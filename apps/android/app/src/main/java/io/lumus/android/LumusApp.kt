package io.lumus.android

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import java.util.concurrent.TimeUnit

class LumusApp : Application() {
    override fun onCreate() {
        super.onCreate()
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
    }

    companion object {
        const val CHANNEL = "reminders"
    }
}
