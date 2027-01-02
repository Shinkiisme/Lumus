package io.lumus.android

import android.content.Context
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.work.CoroutineWorker
import androidx.work.ForegroundInfo
import androidx.work.WorkerParameters
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import uniffi.lumus_core.AlarmWork
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.runAlarmReminders
import uniffi.lumus_core.runReminders

/** One reminder pass, the same one the desktop timer runs. */
class ReminderWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val alarm = inputData.getBoolean("alarm", false)
        // Exact alarms use the latest saved work. A slow OAuth refresh must not delay them.
        if (!alarm) runCatching { syncClassroomAccount(applicationContext, force = false) }
        val completed = try {
            if (alarm) {
                runAlarmReminders(object : AlarmWork {
                    override fun active() = isActive && !isStopped
                })
            } else {
                runReminders()
                true
            }
        } catch (e: LumusException) {
            Log.w("Lumus", "Reminder pass failed: ${e.message}")
            false
        }
        ensureActive()
        finishReminderPass(alarm, { ReminderAlarm.schedule(applicationContext) }) {
            syncGoogle(applicationContext, "sync")
        }
        if (alarm && !completed) Result.retry() else Result.success()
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

internal fun finishReminderPass(alarm: Boolean, schedule: () -> Unit, calendar: () -> Unit) {
    schedule()
    if (!alarm) runCatching(calendar)
}
