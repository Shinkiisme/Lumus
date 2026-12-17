package io.lumus.android

import android.content.Context
import android.util.Log
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.runReminders

/** One reminder pass, the same one the desktop timer runs. */
class ReminderWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        try {
            runReminders()
        } catch (e: LumusException) {
            // A failed pass leaves its state unsaved, so the next period retries it.
            Log.w("Lumus", "Reminder pass failed: ${e.message}")
        }
        runCatching { syncGoogle(applicationContext, "sync") }
        Result.success()
    }
}
