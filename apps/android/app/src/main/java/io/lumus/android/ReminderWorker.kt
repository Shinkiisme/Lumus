package io.lumus.android

import android.content.Context
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.work.CoroutineWorker
import androidx.work.ForegroundInfo
import androidx.work.WorkerParameters
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.runAlarmReminders
import uniffi.lumus_core.runReminders

/** One reminder pass, the same one the desktop timer runs. */
class ReminderWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val alarm = inputData.getBoolean("alarm", false)
        // Exact alarms use the latest saved work. A slow OAuth refresh must not delay them.
        if (!alarm) runCatching { syncClassroomAccount(applicationContext, force = false) }
        try {
            if (alarm) runAlarmReminders() else runReminders()
        } catch (e: LumusException) {
            // A failed pass leaves its state unsaved, so the next period retries it.
            Log.w("Lumus", "Reminder pass failed: ${e.message}")
        }
        runCatching { syncGoogle(applicationContext, "sync") }
        // Deadlines may have changed in this pass: aim the alarm at the next mark.
        ReminderAlarm.schedule(applicationContext)
        Result.success()
    }

    // Only used when an alarm's expedited pass runs before Android 12, as a brief foreground service.
    override suspend fun getForegroundInfo() = ForegroundInfo(
        FOREGROUND_ID,
        NotificationCompat.Builder(applicationContext, LumusApp.CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Đang kiểm tra nhắc hạn")
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .build(),
    )

    private companion object {
        const val FOREGROUND_ID = 7301
    }
}
