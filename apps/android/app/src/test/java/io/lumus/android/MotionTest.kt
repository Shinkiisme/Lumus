package io.lumus.android

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.lumus_core.NoticeInfo

class MotionTest {
    @Test fun reducedMotionDetectsZeroScaleAndClampsDurations() {
        assertTrue(isReducedMotionScale(0f))
        assertFalse(isReducedMotionScale(0.5f))
        assertFalse(isReducedMotionScale(1f))
        assertEquals(260, motionDuration(260, false))
        assertEquals(0, motionDuration(260, true))
        assertEquals(180, fadeDuration(180, false))
        assertEquals(100, fadeDuration(180, true))
        assertEquals(80, fadeDuration(80, true))
    }

    @Test fun directionalHelpersFollowNavigationOrder() {
        assertEquals(1, screenDirection(0, 1))
        assertEquals(-1, screenDirection(2, 1))
        assertEquals(0, screenDirection(1, 1))
        assertEquals(1, tabDirection(Tab.TODAY, Tab.DEADLINES))
        assertEquals(-1, tabDirection(Tab.NEWS, Tab.SUBJECTS))
        assertEquals(0, tabDirection(Tab.CALENDAR, Tab.CALENDAR))
        assertEquals(1, dateDirection(LocalDate.of(2026, 12, 14), LocalDate.of(2026, 12, 21)))
        assertEquals(-1, dateDirection(LocalDate.of(2026, 12, 21), LocalDate.of(2026, 12, 14)))
        assertEquals(0, dateDirection(LocalDate.of(2026, 12, 14), LocalDate.of(2026, 12, 14)))
    }

    @Test fun screenTransitionKeyIsStablePerRouteAndEntity() {
        val a = NoticeInfo(100L, "notice", "A", "https://hcmus.edu.vn/a", "")
        val b = NoticeInfo(200L, "notice", "B", "https://hcmus.edu.vn/b", "")
        assertEquals("home", screenTransitionKey(Screen.Home))
        assertEquals("week", screenTransitionKey(Screen.Week))
        assertEquals("exams", screenTransitionKey(Screen.Exams))
        assertEquals(screenTransitionKey(Screen.Reader(a)), screenTransitionKey(Screen.Reader(a.copy(body = "Updated"))))
        assertNotEquals(screenTransitionKey(Screen.Reader(a)), screenTransitionKey(Screen.Reader(b)))
        assertNotEquals(screenTransitionKey(GuideScreen.Article(0)), screenTransitionKey(GuideScreen.Article(1)))
    }

    @Test fun aThreadGivesWayLessAndLessAndNeverUpwards() {
        assertEquals(0f, bend(-20f, 40f))
        assertEquals(0f, bend(0f, 40f))
        val sag = listOf(5f, 20f, 80f, 400f).map { bend(it, 40f) }
        assertEquals(sag.sorted(), sag)
        assertEquals(true, sag.all { it in 0f..40f })
        // The light is back where it began after one turn, so the loop has no jump.
        assertEquals(pace(0f), pace(PaceTurn), .001f)
    }
}
