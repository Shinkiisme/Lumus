package io.lumus.android

import org.junit.Test
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull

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
    fun everyStepNamesADifferentElement() {
        assertEquals(TOUR.size, TOUR.map { it.spot }.toSet().size)
    }
}
