package io.lumus.android

import org.junit.Test
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import androidx.compose.ui.geometry.Rect

class TourTest {
    @Test
    fun movesToTheNextStepAndStopsAtTheEnds() {
        assertEquals(1, nextTourStep(0, 1, 4, emptySet()))
        assertNull(nextTourStep(3, 1, 4, emptySet()))
        assertNull(nextTourStep(0, -1, 4, emptySet()))
    }

    @Test
    fun skipsStepsWhoseElementIsNotOnScreen() {
        assertEquals(3, nextTourStep(0, 1, 5, setOf(1, 2)))
        assertEquals(0, nextTourStep(3, -1, 5, setOf(1, 2)))
        // Only missing steps remain: the tour is over.
        assertNull(nextTourStep(2, 1, 5, setOf(3, 4)))
    }

    @Test
    fun everyStepNamesADifferentElementInVisualOrder() {
        assertEquals(12, TOUR.size)
        assertEquals(TOUR.size, TOUR.map { it.spot }.toSet().size)
        assertEquals(
            listOf(
                TourSpot.TAB_TODAY,
                TourSpot.TAB_DEADLINES,
                TourSpot.TAB_SUBJECTS,
                TourSpot.TAB_EXAMS,
                TourSpot.TAB_NEWS,
                TourSpot.BELL,
                TourSpot.GEAR,
                TourSpot.PROFILE,
                TourSpot.COURSES,
                TourSpot.GOOGLE,
                TourSpot.PORTAL,
                TourSpot.ALERTS,
            ),
            TOUR.map { it.spot },
        )
    }

    @Test
    fun spotlightStaysOnScreenAndCirclesIconButtons() {
        // A 48dp-ish gear touching the right edge: a circle pulled fully inside the screen.
        val (gear, round) = spotlight(Rect(1100f, 100f, 1260f, 260f), 1260f, 2700f, 18f, 170f)
        assertTrue(round)
        assertTrue(gear.right <= 1260f && gear.left >= 0f && gear.width == 160f)
        // A tab cell reaching into the navigation bar is cut at the bar, with the pad kept.
        val (tab, boxed) = spotlight(Rect(500f, 2500f, 760f, 2800f), 1260f, 2700f, 18f, 170f)
        assertTrue(!boxed)
        assertEquals(2682f, tab.bottom)
        assertEquals(482f, tab.left)
    }
}
