package io.lumus.android

import androidx.compose.ui.graphics.compositeOver
import kotlin.math.hypot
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
        Deadline(site, id.toULong(), false, false, "T$id", "C", due, status, "", "", emptyList(), null)

    private fun lesson(name: String, start: Long, end: Long, off: Boolean = false, note: String = "") =
        LessonInfo("C", name, "", "", "", "E1", note, start, end, off)

    @Test
    fun notificationRoomAndHoursMatchTheTimetable() {
        assertEquals("07:30 đến 10:00, phòng B11", scheduleText("07:30 – 10:00  B11 (LT)", false))
        assertEquals("12:40 đến 15:10, phòng I.41, Nguyễn Văn Cừ", scheduleText("12:40-15:10, phòng I.41 (NVC)", true))
        assertEquals("Đổi phòng sang F206, Linh Trung", scheduleText("Đổi phòng sang F206 (LT)", true))
        assertEquals("Lịch thi ngày 30/12", scheduleText("Lịch thi ngày 30/12", false))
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
    fun onlyAnAppliedChangeForThisDayAttachesToItsLesson() {
        fun change(text: String, applied: Boolean = true) = ChangeInfo(text, "A\n$text", "", "", applied, false, "")
        val moved = lesson("A", at(28, 13), at(28, 15), note = "Đổi phòng")
        val room = change("Đổi phòng ngày 28/12 → E202")
        assertEquals(room, changeFor(moved, today, listOf(room)))
        assertNull(changeFor(moved, today, listOf(change("Đổi phòng ngày 04/01 → E202"))))
        assertNull(changeFor(moved, today, listOf(change("Đổi phòng ngày 28/12 → E202", applied = false))))
        assertNull(changeFor(lesson("A", 0, 1), today, listOf(room)))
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
    fun theNextAssignmentMayBeAPersonalTaskButNotDoneOrLate() {
        val now = at(28, 12)
        val items = listOf(item(1, at(28, 9)), item(2, at(28, 13), DeadlineStatus.SUBMITTED), item(3, at(28, 14), site = PERSONAL), item(4, at(29, 9)))
        assertEquals(3uL, nearestOpen(items, now)?.id)
        assertNull(nearestOpen(items.take(2), now))
    }

    @Test
    fun onlyClassesThatHaveNotEndedStayInStartOrder() {
        val day = listOf(lesson("B", at(28, 13), at(28, 15)), lesson("A", at(28, 7), at(28, 10)), lesson("C", at(28, 16), at(28, 17)))
        assertEquals(listOf("B", "C"), blocksToCome(day, emptyList(), at(28, 12)).map { it.lesson!!.name })
        assertEquals(listOf("C"), blocksToCome(day, emptyList(), at(28, 15)).map { it.lesson!!.name })
    }

    @Test
    fun markerCountsDownToAClassThenThroughIt() {
        val start = at(28, 13)
        val end = at(28, 15, 30)
        assertEquals(Marker("Còn 20 phút", 1 - 20 / 60f), classMarker(start, end, at(28, 12, 40)))
        assertEquals(Marker("Còn 1 giờ 5 phút", 0f), classMarker(start, end, at(28, 11, 55)))
        assertEquals("Còn 1 giờ 20 phút", classMarker(start, end, at(28, 14, 10)).text)
        assertEquals(70 / 150f, classMarker(start, end, at(28, 14, 10)).progress, 0.001f)
    }

    @Test
    fun aTaskSaysItsLargestUnitAndLateWorkHowLate() {
        val now = at(28, 12, 40)
        assertEquals("Còn 8 giờ", taskMarker(at(28, 21), now).text)
        assertEquals(1 - 500 / 1440f, taskMarker(at(28, 21), now).progress, 0.001f)
        assertEquals("Còn 30 phút", taskMarker(at(28, 13, 10), now).text)
        assertEquals("Còn 2 ngày", taskMarker(at(30, 23), now).text)
        assertEquals("Quá hạn", lateText(at(28, 9), now, zone))
        assertEquals("Hôm qua", lateText(at(27, 23), now, zone))
        assertEquals("3 ngày trước", lateText(at(25, 23), now, zone))
        assertEquals("ngày mai", dayWords(today.plusDays(1), today))
        assertEquals("thứ Bảy, 2 tháng 1", dayWords(LocalDate.of(2027, 1, 2), today))
    }

    @Test
    fun aWaitingChangeReadsAsATitleAndOneLine() {
        assertEquals(
            "Học bù Cơ sở dữ liệu" to "Thứ Ba, 13:00 đến 15:30, phòng F104",
            changeCard("Cơ sở dữ liệu\nHọc bù 29/12, 13:00–15:30, F104", today),
        )
        assertEquals(
            "Học bù A" to "Thứ Ba, 13:00 đến 15:30, phòng F104",
            changeCard("A\nHọc bù 29/12, 13:00 đến 15:30, phòng F104", today),
        )
        assertEquals("Nghỉ A" to "Thứ Hai, 4 tháng 1", changeCard("A\nNghỉ 04/01", today))
        assertEquals("Đổi phòng A" to "Từ Thứ Hai, 4 tháng 1, phòng E202", changeCard("A\nĐổi phòng từ 04/01, phòng E202", today))
        assertEquals("Đổi phòng A" to "Thứ Hai, 28 tháng 12, phòng E202", changeCard("A\nĐổi phòng ngày 28/12 → E202", today))
        assertEquals("A" to "Hạn mới 17:00 23/12", changeCard("A\nHạn mới 17:00 23/12", today))
    }

    @Test
    fun aSchoolNoticeIsOneCardHoweverManyClassesItChanges() {
        fun off(name: String, notice: String, applied: Boolean = false) =
            ChangeInfo("$name $notice $applied", "$name\nNghỉ 01/01", "", notice, applied, false, "", notice, "Nghỉ 2 buổi", listOf("A", "B"), false)
        val single = ChangeInfo("x", "A\nNghỉ 04/01", "", "", false, false, "")
        val cards = changeCards(listOf(off("A", "n1"), single, off("B", "n1"), off("A", "n1", true), off("A", "n2")))
        assertEquals(listOf("A n1 false", "x", "A n1 true", "A n2 false"), cards.map { it.id })
        assertEquals("1\n2\n3\n4\nvà 2 mục nữa", cardLines((1..6).map(Int::toString)))
        assertEquals("1\n2\n3\n4\n5", cardLines((1..5).map(Int::toString)))
        val moved = lesson("A", at(28, 13), at(28, 15), note = "Đổi lịch")
        val move = ChangeInfo("m", "A\nCác buổi từ 28/12 chuyển sang thứ hai, 13:00 đến 15:00", "", "n", true, false, "")
        assertEquals(move, changeFor(moved, today, listOf(move)))
    }

    @Test
    fun aMovedClassRecallsItsUsualRoomFromAnotherWeek() {
        val moved = lesson("A", at(28, 13), at(28, 15), note = "Đổi phòng").apply { room = "E202" }
        val usual = LessonInfo("C", "A", "", "", "", "E105", "", moved.start + 7 * 86_400, moved.end + 7 * 86_400, false)
        assertEquals("E105", formerRoom(moved, listOf(moved, usual)))
        assertNull(formerRoom(moved, listOf(moved)))
        assertNull(formerRoom(usual, listOf(moved, usual)))
    }

    @Test
    fun courseTextStaysReadableEvenWhereAHatchLineCrossesIt() {
        for (dark in listOf(false, true)) for (index in listOf(null) + (0..9)) for (kind in listOf(BlockKind.Normal, BlockKind.Next, BlockKind.Exam)) {
            // An exam always belongs to a course.
            if (index == null && kind == BlockKind.Exam) continue
            val paint = blockPaint(index, kind, dark)
            val secondary = paint.text.copy(alpha = 0.86f)
            for (fill in listOf(paint.start, paint.end)) {
                val line = paint.line.compositeOver(fill)
                assertTrue("$index $kind $dark", contrast(paint.text, fill) >= 4.5f)
                assertTrue("$index $kind $dark", contrast(paint.text, line) >= 4.5f)
                assertTrue("$index $kind $dark", contrast(secondary.compositeOver(fill), fill) >= 4.5f)
                // Only the thickest lines, in the bottom right corner where no text starts.
                assertTrue("$index $kind $dark", contrast(secondary.compositeOver(line), line) >= 3.4f)
            }
        }
    }

    @Test
    fun linesAreHairThinUnderTheTextOfABlock() {
        // Name and time of the next class and of a later row, as laid out on a 412dp phone.
        for ((size, hatch, text) in listOf(
            Triple(368f to 156f, Hatch(0.47f, 0.74f), 170f to 70f),
            Triple(368f to 66f, Hatch(0.52f, 0.95f), 210f to 60f),
        )) {
            val under = hatchLines(size.first, size.second, hatch).flatMap { line ->
                (0 until line.size / 4).filter { line[it * 2] <= text.first && line[it * 2 + 1] in 0f..text.second }
                    .map { hypot(line[it * 2] - line[line.size - 2 - it * 2], line[it * 2 + 1] - line[line.size - 1 - it * 2]) }
            }
            assertTrue("$size", under.all { it <= 0.35f })
        }
    }

    @Test
    fun hatchLinesStayOffTheTextAndThickenToTheBottomRight() {
        val lines = hatchLines(368f, 156f, Hatch(0.47f, 0.74f))
        assertTrue(lines.size > 20)
        fun widest(p: FloatArray) = (0 until p.size / 4).maxOf { hypot(p[it * 2] - p[p.size - 2 - it * 2], p[it * 2 + 1] - p[p.size - 1 - it * 2]) }
        assertTrue(lines.all { line -> (0 until line.size step 2).maxOf { line[it] } > 368 * 0.3f })
        assertTrue(lines.all { widest(it) <= 1.76f })
        assertTrue(widest(lines.last()) > widest(lines.first()))
    }

    @Test
    fun aRoomNeverCarriesItsCampusAndTheCampusShowsOnlyWhenThereAreTwo() {
        assertEquals("F206" to "Linh Trung", splitRoom("F206 (LT)"))
        assertEquals("I.41" to "Nguyễn Văn Cừ", splitRoom("I.41 (NVC)"))
        assertEquals("GD2_A" to "Nguyễn Văn Cừ", splitRoom("GD2_A, NVC"))
        assertEquals("Trực tuyến" to null, splitRoom("Trực tuyến"))
        assertEquals("phòng C23", roomLine("C23 (LT)", false))
        assertEquals("phòng C23, Linh Trung", roomLine("C23 (LT)", true))
        assertEquals("Phòng I.41, cơ sở Nguyễn Văn Cừ", lessonRoom("I.41 (NVC)"))
        fun at(room: String) = lesson("A", 0, 1).apply { this.room = room }
        assertFalse(onTwoCampuses(listOf(at("E1 (LT)"), at("E2 (LT)"), at("Trực tuyến"))))
        assertTrue(onTwoCampuses(listOf(at("E1 (LT)"), at("I92 (NVC)"))))
    }

    @Test
    fun anExamIsNotCalledALesson() {
        assertEquals("Kế tiếp là ca thi lúc 09:55 12 tháng 1", comingUp(true, "09:55", "12 tháng 1"))
        assertEquals("Tiết kế tiếp là 07:30 ngày mai", comingUp(false, "07:30", "ngày mai"))
        assertEquals("Hôm nay thi xong rồi", dayOver(lessons = false, exams = true))
        assertEquals("Hôm nay hết tiết rồi", dayOver(lessons = true, exams = true))
    }
}
