package io.lumus.android

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.WorkManager
import androidx.work.workDataOf
import uniffi.lumus_core.nextReminderAt

/**
 * Wakes the phone at the next reminder mark, even in Doze, and runs one reminder pass then.
 * The 15-minute periodic work keeps syncing Courses; Doze can hold it back for hours.
 */
class ReminderAlarm : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == null) {
            // Expedited work may run while the alarm's Doze allowance lasts; ordinary jobs wait for it to end.
            val work = OneTimeWorkRequestBuilder<ReminderWorker>()
                .setInputData(workDataOf("alarm" to true))
                .setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
                .build()
            WorkManager.getInstance(context).enqueueUniqueWork("reminder-alarm", ExistingWorkPolicy.REPLACE, work)
        } else {
            val pending = goAsync()
            Thread {
                try {
                    schedule(context.applicationContext)
                } finally {
                    pending.finish()
                }
            }.start()
        }
    }

    companion object {
        /** Sets (or clears) the alarm for the nearest mark the core knows about. */
        fun schedule(context: Context) {
            val alarms = context.getSystemService(AlarmManager::class.java) ?: return
            val pending = PendingIntent.getBroadcast(
                context, 0, Intent(context, ReminderAlarm::class.java),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            val now = System.currentTimeMillis() / 1000
            val at = runCatching { nextReminderAt(now) }.getOrNull()
            if (at == null) {
                alarms.cancel(pending)
                return
            }
            // A few seconds past the mark, so the pass sees it as reached.
            val wake = (at + 30) * 1000
            val exact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms()
            if (exact) {
                alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, wake, pending)
            } else {
                // Without the exact-alarm grant Android may shift this by a few minutes, still through Doze.
                alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, wake, pending)
            }
        }
    }
}
