package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Test

class ReminderWorkerTest {
    @Test
    fun alarmIsArmedBeforePeriodicCalendarSync() {
        for (alarm in listOf(true, false)) {
            val calls = mutableListOf<String>()
            finishReminderPass(alarm, { calls.add("arm") }) { calls.add("calendar") }
            assertEquals(if (alarm) listOf("arm") else listOf("arm", "calendar"), calls)
        }
    }
}
