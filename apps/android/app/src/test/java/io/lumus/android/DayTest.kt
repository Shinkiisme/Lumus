package io.lumus.android

import androidx.compose.ui.graphics.Color
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.assertFalse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.lumus_core.ChangeInfo
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.LessonInfo

class DayTest {
    private val zone = ZoneId.of("Asia/Ho_Chi_Minh")
    private val today = LocalDate.of(2026, 12, 28)
    private fun at(day: Int, hour: Int, minute: Int = 0) =
        LocalDateTime.of(2026, 12, day, hour, minute).atZone(zone).toEpochSecond()

    private fun item(id: Int, due: Long, status: DeadlineStatus = DeadlineStatus.OPEN, site: String = "hcmus") =
        Deadline(site, id.toULong(), false, false, "T$id", "C", due, status, "", "", emptyList())

    private fun lesson(name: String, start: Long, end: Long, off: Boolean = false, note: String = "") =
        LessonInfo("C", name, "", "", "", "E1", note, start, end, off)

    @Test
    fun nearestSkipsDoneOverdueAndPersonal() {
        val now = at(28, 12)
        val items = listOf(
            item(1, at(28, 9)),
            item(2, at(28, 13), DeadlineStatus.SUBMITTED),
            item(3, at(28, 14), site = PERSONAL),
            item(4, at(29, 9)),
            item(5, at(28, 21), DeadlineStatus.DRAFT),
        )
        assertEquals(5uL, nearestDeadline(items, now)?.id)
        assertNull(nearestDeadline(items.take(3), now))
    }

    @Test
    fun theStripStartsTodayAndForgetsAPickThatIsPast() {
        assertEquals(List(7) { today.plusDays(it.toLong()) }, stripDays(today))
        assertEquals(today, shownDay(null, today))
        assertEquals(today.plusDays(6), shownDay(today.plusDays(6).toEpochDay(), today))
        assertEquals(today, shownDay(today.minusDays(1).toEpochDay(), today))
        assertEquals(today, shownDay(today.plusDays(7).toEpochDay(), today))
    }

    @Test
    fun todayKeepsLastNightAndOverdueWorkButNotFinishedWork() {
        val items = listOf(
            item(1, at(29, 1)),
            item(2, at(28, 8)),
            item(3, at(28, 20), DeadlineStatus.SUBMITTED),
            item(4, at(29, 9)),
        )
        assertEquals(listOf(2uL, 1uL), dueOn(items, today, at(28, 12), zone).map { it.id })
        assertEquals(listOf(4uL), dueOn(items, today.plusDays(1), at(28, 12), zone).map { it.id })
    }

    @Test
    fun nowLineFollowsWhatHasStarted() {
        val starts = listOf(at(28, 7), at(28, 13), at(28, 21))
        assertEquals(0, nowIndex(starts, at(28, 6)))
        assertEquals(1, nowIndex(starts, at(28, 12, 40)))
        assertEquals(2, nowIndex(starts, at(28, 13)))
        assertEquals(3, nowIndex(starts, at(28, 23)))
    }

    @Test
    fun timelineIsInTimeOrderAndClashesAreNamed() {
        val a = lesson("A", at(28, 13), at(28, 15))
        val b = lesson("B", at(28, 14), at(28, 16))
        val entries = timeline(listOf(a, b), listOf(item(1, at(28, 13, 30))), emptyList(), emptyList())
        assertEquals(listOf(at(28, 13), at(28, 13, 30), at(28, 14)), entries.map { it.at })
        assertEquals("A", clashWith(b, listOf(a, b)))
        assertNull(clashWith(a, listOf(a, b)))
    }

    @Test
    fun markerPrefersExamThenWorkThenDayOff() {
        val off = listOf(lesson("A", 0, 1, off = true))
        assertEquals("Thi", dayMarker(1, 2, off))
        assertEquals("2 bài", dayMarker(0, 2, off))
        assertEquals("Nghỉ", dayMarker(0, 0, off))
        assertEquals("", dayMarker(0, 0, emptyList()))
    }

    @Test
    fun onlyAnAppliedChangeForThisDayAttachesToItsLesson() {
        fun change(text: String, applied: Boolean = true) = ChangeInfo(text, "A\n$text", "", "", applied, false)
        val moved = lesson("A", at(28, 13), at(28, 15), note = "Đổi phòng")
        val room = change("Đổi phòng ngày 28/12 → E202")
        assertEquals(room, changeFor(moved, today, listOf(room)))
        assertNull(changeFor(moved, today, listOf(change("Đổi phòng ngày 04/01 → E202"))))
        assertNull(changeFor(moved, today, listOf(change("Đổi phòng ngày 28/12 → E202", applied = false))))
        assertNull(changeFor(lesson("A", 0, 1), today, listOf(room)))
    }

    @Test
    fun anEmptyDayNeverClaimsMoreThanItsSourcesKnow() {
        assertEquals(NO_DATA, emptyDayText(courses = false, timetable = false, today = true))
        assertTrue("deadline" !in emptyDayText(false, true, true).substringBefore('.'))
        assertTrue("Chưa có thời khoá biểu" in emptyDayText(true, false, true))
        assertEquals("Ngày này không có lịch học hay deadline nào.", emptyDayText(true, true, false))
    }

    @Test
    fun filtersBecomeRemovableChips() {
        assertEquals(emptyList<String>(), filterChips(null, false, false))
        assertEquals(listOf("Bản nháp", "Nhóm theo môn"), filterChips(StatusFilter.DRAFT, true, false))
        assertNull(monthNote(today, today))
        assertEquals("thg 1", monthNote(LocalDate.of(2027, 1, 2), today))
        assertEquals("CN", shortWeekday(LocalDate.of(2027, 1, 3)))
    }

    @Test
    fun lessonTextStaysReadableEvenWhereAHatchLineCrossesIt() {
        for (dark in listOf(false, true)) for (accent in SUBJECT_LIGHT) {
            val block = lessonColors(accent, dark)
            val secondary = Color(if (dark) 0xFFB9BDC9 else 0xFF4B505B)
            for (ground in listOf(block.fill, block.line)) {
                assertTrue("$accent $dark", contrast(block.name, ground) >= 4.5f)
                assertTrue("$accent $dark", contrast(secondary, ground) >= 4.5f)
            }
        }
    }

    @Test fun freeTimeFollowsAClassNeverADeadline() {
        fun h(hours: Double) = (hours * 3600).toLong()
        fun block(from: Double, to: Double) = Busy(h(from), h(to))
        fun due(at: Double) = Busy(h(at), h(at))
        // After the class until the first deadline, and nothing between the two deadlines.
        assertEquals(listOf(Gap(h(15.5), h(21.0), false)), freeGaps(listOf(due(23.99), due(21.0), block(13.0, 15.5)), null))
        assertEquals(emptyList<Gap>(), freeGaps(listOf(due(9.0), due(21.0)), null))
        // Overlaps merge, a deadline inside a class changes nothing, and 59 minutes is not a gap.
        assertEquals(emptyList<Gap>(), freeGaps(listOf(block(7.0, 12.0), block(8.0, 9.0), due(11.0), block(12.98, 14.0)), null))
        assertEquals(listOf(Gap(h(12.0), h(14.0), false)), freeGaps(listOf(block(7.0, 12.0), due(8.0), block(14.0, 15.0)), null))
        // A running gap counts from now, and shows only before a class, exam or event.
        val day = listOf(block(7.0, 9.0), block(13.0, 15.0))
        assertEquals(listOf(Gap(h(10.0), h(13.0), true)), freeGaps(day, h(10.0)))
        assertEquals(emptyList<Gap>(), freeGaps(day, h(12.5)))
        assertEquals(emptyList<Gap>(), freeGaps(listOf(block(7.0, 9.0), due(21.0)), h(10.0)))
        assertEquals(1, freeGaps(listOf(block(7.0, 9.0), due(13.0), Busy(h(13.0), null)), h(10.0)).size)
        // Nobody knows when an exam ends.
        assertEquals(emptyList<Gap>(), freeGaps(listOf(Busy(h(8.0), null), due(10.0), block(13.0, 15.0)), null))
        assertEquals("Trống 3 giờ", freeText(h(3.0) + 29 * 60))
        assertEquals("Trống 5 giờ rưỡi", freeText(h(5.5) + 29 * 60))
        assertEquals("Trống 1 giờ", freeText(h(1.0)))
    }

    @Test fun finishedClassesShrinkAndTomorrowIsSpelledOutOnceTodayHasNone() {
        fun lesson(end: Long, off: Boolean = false) = LessonInfo("C", "Môn", "", "", "", "E1", "", end - 100, end, off)
        assertTrue(lessonEnded(lesson(200), 200))
        assertFalse(lessonEnded(lesson(200), 199))
        assertFalse(lessonEnded(lesson(200, off = true), 300))
        val next = listOf(lesson(900))
        assertTrue(listsTomorrow(listOf(lesson(200), lesson(400, off = true)), next, 300))
        assertTrue(listsTomorrow(emptyList(), next, 300))
        assertFalse(listsTomorrow(listOf(lesson(400)), next, 300))
        assertFalse(listsTomorrow(emptyList(), emptyList(), 300))
    }
}
