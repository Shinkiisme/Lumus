package io.lumus.android

import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus

class AgendaTest {
    private val zone = ZoneId.of("Asia/Ho_Chi_Minh")
    private fun at(day: Int, hour: Int) = LocalDateTime.of(2026, 12, day, hour, 0).atZone(zone).toEpochSecond()
    private fun item(id: Long, due: Long, status: DeadlineStatus = DeadlineStatus.OPEN, site: String = "fit") =
        Deadline(site, id.toULong(), false, false, "Bài $id", "Môn", due, status, "", "https://x/$id", emptyList())

    @Test
    fun groupsByDayWithOverdueWorkFirst() {
        val now = at(17, 9)
        val list = listOf(
            item(1, at(18, 23)),
            item(2, at(17, 23)),
            item(3, at(15, 23)),
            item(4, at(14, 23), DeadlineStatus.SUBMITTED),
            item(5, at(1, 23)),
            item(6, at(21, 8)),
        )
        val s = sections(list, now, zone)
        assertEquals(listOf("Quá hạn", "Hôm nay", "Ngày mai", "Thứ Hai, 21/12"), s.map { it.title })
        // Submitted past work and anything older than a week are left out.
        assertEquals(listOf(3uL), s[0].items.map { it.id })
        assertEquals("Thứ Năm, 17/12 · 23:00", dueText(at(17, 23), zone))
    }

    @Test
    fun asksForTheNearestUncheckedItemsPerSite() {
        val now = at(17, 9)
        val list = (1L..6L).map { item(it, at(17 + it.toInt() % 3, 10), DeadlineStatus.PENDING) } +
            item(7, at(18, 10), DeadlineStatus.OPEN) + item(8, at(19, 10), DeadlineStatus.PENDING, "hcmus")
        val asked = unchecked(list, now)
        assertEquals(4, asked.getValue("fit").size)
        assertEquals(listOf(8uL), asked.getValue("hcmus").map { it.id })
    }
}
