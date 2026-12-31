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
        Deadline(site, id.toULong(), false, false, "Bài $id", "Môn", due, status, "", "", emptyList(), null)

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
}
