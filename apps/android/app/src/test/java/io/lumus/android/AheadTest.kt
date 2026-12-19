package io.lumus.android

import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus

class AheadTest {
    private val zone = ZoneId.of("Asia/Ho_Chi_Minh")
    private val today = LocalDate.of(2026, 12, 10)
    private fun at(day: Int, hour: Int = 9) = LocalDateTime.of(2026, 12, day, hour, 0).atZone(zone).toEpochSecond()
    private fun item(id: Long, due: Long, status: DeadlineStatus = DeadlineStatus.OPEN, site: String = "fit") =
        Deadline(site, id.toULong(), false, false, "Bài $id", "Môn", due, status, "", "", emptyList())

    @Test
    fun weekAheadTakesDayAfterTomorrowThroughSevenDaysAndThreeItems() {
        val items = listOf(
            item(1, at(11)), // tomorrow: not here
            item(2, at(12)), item(3, at(13)), item(4, at(14)), item(5, at(15)),
            item(6, at(17, 4)), // 04:00 on the 17th is still the 16th, inside the week
            item(7, at(18)), // 8 days away
            item(8, at(13), DeadlineStatus.SUBMITTED),
        )
        val rows = weekAhead(items, emptyList(), today, zone)
        assertEquals(listOf(2L, 3L, 4L), rows.map { it.deadline!!.id.toLong() })
        assertEquals(listOf(2L, 3L, 4L), rows.map { it.days })
        assertEquals(6L, weekAhead(listOf(item(6, at(17, 4))), emptyList(), today, zone).single().days)
    }

    @Test
    fun weekAheadOnlyFallsBackToDaysEightThroughFourteenWhenNeeded() {
        val later = listOf(item(1, at(24)), item(2, at(18)), item(3, at(25)))
        val firstWeek = item(4, at(17))
        fun days(items: List<Deadline>) = weekAhead(items, emptyList(), today, zone).map { it.days }
        assertEquals(listOf(7L), days(later + firstWeek))
        assertEquals(listOf(8L, 14L), days(later + firstWeek.copy(status = DeadlineStatus.SUBMITTED)))
        assertEquals(listOf(8L, 9L, 10L), days(later + listOf(item(5, at(19)), item(6, at(20)))))
        assertTrue(days(listOf(item(7, at(25)))).isEmpty())
    }

    @Test
    fun manualCompletionKeepsOriginalStatusAndOtherSites() {
        val task = item(1, at(11))
        val agenda = uniffi.lumus_core.Deadlines(at(10), listOf(task, task.copy(site = "other")), emptyList(), false)
        val ui = UiState(agenda = agenda, completed = setOf(task.completionKey()))
        val shown = allDeadlines(ui, at(10))
        assertEquals(DeadlineStatus.SUBMITTED, shown.first().status)
        assertEquals(DeadlineStatus.OPEN, shown.last().status)
        assertEquals(DeadlineStatus.OPEN, task.status)
        assertEquals(agenda.items, allDeadlines(ui.copy(completed = emptySet()), at(10)))
    }

    @Test
    fun statusFiltersBucketAndCount() {
        val items = listOf(
            item(1, at(12)), item(2, at(12), DeadlineStatus.PENDING), item(3, at(12), DeadlineStatus.UNKNOWN),
            item(4, at(12), DeadlineStatus.DRAFT), item(5, at(12), DeadlineStatus.SUBMITTED),
        )
        assertEquals(listOf(2L, 3L), filterByStatus(items, StatusFilter.UNKNOWN).map { it.id.toLong() })
        assertEquals(items, filterByStatus(items, null))
        assertEquals(
            mapOf(StatusFilter.OPEN to 1, StatusFilter.DRAFT to 1, StatusFilter.SUBMITTED to 1, StatusFilter.UNKNOWN to 2),
            statusCounts(items, null),
        )
        // The active filter stays offered at zero so it can be turned off.
        assertEquals(mapOf(StatusFilter.DRAFT to 0), statusCounts(listOf(item(1, at(12))).drop(1), StatusFilter.DRAFT))
        assertEquals("Cần làm", StatusFilter.OPEN.label(true))
        assertEquals("Chưa nộp", StatusFilter.OPEN.label(false))
    }

    @Test
    fun showTomorrowLessonsDependsOnlyOnRemainingTodayLessons() {
        assertTrue(showTomorrowLessons(lessonsTodayEmpty = true, lessonsTomorrowNotEmpty = true))
        assertFalse(showTomorrowLessons(lessonsTodayEmpty = false, lessonsTomorrowNotEmpty = true))
        assertFalse(showTomorrowLessons(lessonsTodayEmpty = true, lessonsTomorrowNotEmpty = false))
        assertFalse(showTomorrowLessons(lessonsTodayEmpty = false, lessonsTomorrowNotEmpty = false))
    }

    @Test
    fun aheadHeadingReflectsFreeDayAndHorizon() {
        val soon = listOf(AheadRow(at(13), item(1, at(13)), null, 3L))
        val later = listOf(AheadRow(at(18), item(2, at(18)), null, 8L))
        assertEquals("Làm trước cho tuần này", aheadHeading(free = true, week = soon))
        assertEquals("Sắp tới", aheadHeading(free = true, week = later))
        assertEquals("Sắp tới", aheadHeading(free = false, week = soon))
        assertEquals("Sắp tới", aheadHeading(free = false, week = later))
    }
}
