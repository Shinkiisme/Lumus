package io.lumus.android

import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.lumus_core.DomMood

class DomTest {
    @Test
    fun moodFollowsTheClassBoundariesAndLateWork() {
        val lessons = listOf(3600L..7200L)
        fun mood(now: Long, open: Boolean = false) = domMood(now, lessons, open, ZoneOffset.UTC)
        assertEquals(DomMood.DAY, mood(3479))
        assertEquals(DomMood.HURRY, mood(3480))
        assertEquals(DomMood.CLASS, mood(3600))
        assertEquals(DomMood.OVER, mood(7200))
        assertEquals(DomMood.LATE, mood(22 * 3600, true))
        assertEquals(DomMood.OVER, mood(22 * 3600))
        assertEquals(DomMood.DAY, domMood(7200, emptyList(), false, ZoneOffset.UTC))
    }
}
