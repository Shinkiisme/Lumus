package io.lumus.android

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus

class AgendaTest {
    @Test
    fun noticeLabelsKeepTitlesAndSeparateSites() {
        assertEquals("Diễn đàn, FIT" to "Seminar, nhóm 2",
            noticeHeading("Bài mới trên diễn đàn", "FIT, Seminar, nhóm 2\nMôn học"))
        assertEquals("Nhắc hạn nộp" to "Lab, bài 1",
            noticeHeading("Sắp đến hạn", "Lab, bài 1\nMôn học"))
    }

    @Test
    fun coursesSubmissionOverridesLocalMark() {
        val task = item(1, at(20, 12))
        val agenda = uniffi.lumus_core.Deadlines(0, listOf(task), emptyList(), false)
        val marked = UiState(agenda = agenda, completed = setOf(task.completionKey()))
        assertTrue(marked.canUndoMark(task))
        assertTrue(task.copy(site = PERSONAL, description = "Các nhóm đăng ký").hasGroupMarker())
        assertFalse(task.copy(site = PERSONAL, description = "Bài cá nhân").hasGroupMarker())
        assertEquals("done", marked.answerKind(allDeadlines(marked, 0).single()))
        assertEquals("done", marked.answerKind(task.copy(site = PERSONAL, status = DeadlineStatus.SUBMITTED)))
        val synced = agenda.copy(items = listOf(task.copy(status = DeadlineStatus.SUBMITTED)))
        assertFalse(marked.copy(agenda = synced).canUndoMark(task))
        assertEquals("submitted", marked.copy(agenda = synced).answerKind(synced.items.single()))
    }

    @Test
    fun caretFollowsInsertedSeparators() {
        val formatted = "09:55 20/12/2026"
        val paste = TextFieldValue().overtype(TextFieldValue(formatted, TextRange(16)), 12)
        assertEquals(TextFieldValue("095520122026", TextRange(12)), paste)
        val offsets = dateMask { formatted }.filter(AnnotatedString(paste.text)).offsetMapping
        for ((digit, pos) in listOf(0, 1, 3, 4, 6, 7, 9, 10, 12, 13, 14, 15, 16).withIndex()) {
            assertEquals(pos, offsets.originalToTransformed(digit))
            assertEquals(digit, offsets.transformedToOriginal(pos))
        }
        assertEquals(4, dateMask { "09:55 " }.filter(AnnotatedString("0955")).offsetMapping.transformedToOriginal(6))
        assertEquals(3, dateMask { "3_/12" }.filter(AnnotatedString("3_12")).offsetMapping.originalToTransformed(2))
    }

    @Test
    fun aDigitIsReplacedInPlace() {
        fun edit(old: String, new: String, caret: Int) =
            TextFieldValue(old).overtype(TextFieldValue(new, TextRange(caret)), 8).let { it.text to it.selection.end }
        val day = "30122026"
        // Typing right after the 3 replaces the 0; the rest stays.
        assertEquals("31122026" to 2, edit(day, "310122026", 2))
        // Equal digits: the caret decides which one is meant.
        assertEquals("11122026" to 3, edit("11022026", "111022026", 3))
        // Backspace leaves a gap that the next digit fills.
        assertEquals("3_122026" to 1, edit(day, "3122026", 1))
        assertEquals("31122026" to 2, edit("3_122026", "31_122026", 2))
        // A selection is cleared or typed over without moving the rest.
        assertEquals("30__2026" to 2, edit(day, "302026", 2))
        assertEquals("300_2026" to 3, edit(day, "3002026", 3))
        assertEquals("" to 0, edit(day, "", 0))
        assertEquals("5" to 1, edit(day, "5", 1))
        assertEquals("3012202" to 7, edit(day, "3012202", 7))
        // Full, or not a digit: nothing changes.
        assertEquals(day to 8, edit(day, "301220267", 9))
        assertEquals(day, edit(day, "3-0122026", 2).first)
        assertFalse(validateTask("Việc", "3_122026", "0930").valid)
    }

    private val zone = ZoneId.of("Asia/Ho_Chi_Minh")
    private fun at(day: Int, hour: Int) = LocalDateTime.of(2026, 12, day, hour, 0).atZone(zone).toEpochSecond()
    private fun item(id: Long, due: Long, status: DeadlineStatus = DeadlineStatus.OPEN, site: String = "fit") =
        Deadline(site, id.toULong(), false, false, "Bài $id", "Môn", due, status, "", "https://x/$id", emptyList(), null)

    @Test
    fun portalCanAskForLoginAgainAndIgnoresLateMessages() {
        val reading = PortalPhase.Login.afterMessage("hide")
        assertEquals(PortalPhase.Reading, reading)
        assertEquals(reading, reading.afterMessage("hide"))
        assertEquals(PortalPhase.Login, reading.afterMessage("show"))
        val saving = reading.afterMessage("""{"terms":[]}""")
        assertEquals(PortalPhase.Saving, saving)
        assertEquals(saving, saving.afterMessage("show"))
        assertEquals(PortalPhase.Idle, PortalPhase.Idle.afterMessage("hide"))
    }

    @Test
    fun hidesOnlyStandaloneLinksAlreadyShownAsActions() {
        val url = "https://example.org/details"
        val d = item(1, at(17, 9)).copy(
            description = "Xem $url trước khi nộp.\n$url\nhttps://example.org/other",
            links = listOf(uniffi.lumus_core.Link("Đề bài", url)),
        )
        assertEquals("Xem $url trước khi nộp.\nhttps://example.org/other", detailDescription(d))
        assertEquals(d.description, detailDescription(d.copy(anchors = "[]")))
    }

    @Test
    fun syncTimeIncludesTheDateOnlyForOlderUpdates() {
        val now = at(17, 10)
        assertEquals("Cập nhật lúc 09:00", syncText(at(17, 9), now, zone))
        assertEquals("Cập nhật lúc 23:00 ngày 16/12/2026", syncText(at(16, 23), now, zone))
    }

    @Test
    fun labelsTermsByAcademicYear() {
        assertEquals("2026–2027", academicYear("26-27/1"))
        assertEquals("2025–2026", academicYear("25-26/3"))
        assertEquals("", academicYear(""))
    }

    @Test
    fun groupsOnlyFutureDeadlinesByDay() {
        val now = at(17, 9)
        val list = listOf(
            item(1, at(18, 23)),
            item(2, at(17, 23)),
            item(3, at(15, 23)),
            item(4, at(14, 23), DeadlineStatus.SUBMITTED),
            item(5, at(1, 23)),
            item(6, at(21, 8)),
            item(7, now),
            item(8, now - 1),
            item(9, now + 1, DeadlineStatus.SUBMITTED),
        )
        val s = sections(list, now, zone)
        // Unsubmitted overdue work comes first; submitted overdue work is gone.
        assertEquals(listOf(5uL, 3uL, 8uL, 7uL, 9uL, 2uL, 1uL, 6uL), s.flatMap { it.items }.map { it.id })
        assertEquals(listOf("Hôm nay", "Ngày mai", "Thứ Hai"), s.takeLast(3).map { it.title })
        assertEquals("21/12", shortDate(s.last().date))
        assertEquals("Thứ Năm, 17/12 lúc 23:00", dueText(at(17, 23), zone))
    }

    @Test
    fun earlyDeadlineStaysVisibleAcrossMidnight() {
        val due = at(18, 3)
        val today = java.time.LocalDate.of(2026, 12, 17)
        assertEquals(today, agendaDay(due, today, zone))
        assertEquals(today.plusDays(1), agendaDay(due, today.plusDays(1), zone))
        assertEquals(today.plusDays(1), agendaDay(at(18, 5), today, zone))
    }

    @Test
    fun afterMidnightTomorrowIsTheNextCalendarDay() {
        val now = LocalDateTime.of(2026, 12, 20, 1, 55).atZone(zone).toEpochSecond()
        val open = listOf(item(1, at(19, 20)), item(2, at(20, 0)), item(3, at(20, 21)), item(4, at(21, 9)), item(5, at(22, 12)))
        val (today, tomorrow) = splitTodayTomorrow(open, now, zone)
        assertEquals(listOf(1L, 2L, 3L), today.map { it.id.toLong() })
        assertEquals(listOf(4L), tomorrow.map { it.id.toLong() })
        assertEquals("Còn 2 ngày", todayRemaining(item(5, at(22, 12)), now, zone))
    }

    @Test
    fun countsDownOnlyOnTheDayItIsDue() {
        val now = at(17, 9)
        assertEquals("Còn 14 giờ 0 phút", remaining(item(1, at(17, 23)), now, zone))
        assertEquals("Còn 30 phút", remaining(item(2, now + 30 * 60), now, zone))
        assertEquals("Đã quá hạn", remaining(item(3, at(17, 8)), now, zone))
        assertEquals("", remaining(item(4, at(18, 9)), now, zone))
        // Due before 05:00 tomorrow is still tonight's work.
        assertEquals("Còn 18 giờ 0 phút", remaining(item(5, at(18, 3)), now, zone))
        assertEquals("", remaining(item(6, at(17, 23), DeadlineStatus.SUBMITTED), now, zone))
    }

    @Test
    fun todayCountdownKeepsSameDayPrecisionAndExtendsToFutureStudyDays() {
        val now = at(17, 9)
        assertEquals("", todayRemaining(item(1, at(18, 9), DeadlineStatus.SUBMITTED), now, zone))
        assertEquals("Đã quá hạn", todayRemaining(item(2, at(17, 8)), now, zone))
        assertEquals("Còn 30 phút", todayRemaining(item(3, now + 30 * 60), now, zone))
        assertEquals("Còn 25 giờ", todayRemaining(item(4, at(18, 9) + 30 * 60), now, zone))
        assertEquals("Còn 2 ngày", todayRemaining(item(5, at(19, 9)), now, zone))
        assertEquals("Còn 2 ngày", todayRemaining(item(6, at(20, 4)), now, zone))
    }

    @Test
    fun asksForTheNearestUncheckedItemsPerSite() {
        val now = at(17, 9)
        val list = (1L..6L).map { item(it, at(17 + it.toInt() % 3, 10), DeadlineStatus.PENDING) } +
            item(7, at(18, 10), DeadlineStatus.OPEN) + item(8, at(19, 10), DeadlineStatus.PENDING, "hcmus")
        val past = (9L..13L).map { item(it, at(16, 9), DeadlineStatus.PENDING) }
        val asked = unchecked(past + list, now)
        assertEquals(emptyList<Deadline>(), asked.getValue("fit").filter { it.due <= now })
        assertEquals(4, asked.getValue("fit").size)
        assertEquals(listOf(8uL), asked.getValue("hcmus").map { it.id })
    }

    @Test fun searchAndGrouping() {
        assertEquals("do an", searchKey("Đồ Án"))
        val due = at(18, 12)
        val rows = listOf(item(1, due), item(2, due, site = "hcmus"), item(3, due, site = PERSONAL))
        assertEquals(3, byCourse(rows).size)
        assertEquals(3, sections(rows, due, zone).flatMap { it.items }.size)
    }
    @Test fun restoreTabSafely() {
        assertEquals(Tab.TODAY, restoredTab("removed"))
        assertEquals(Tab.TODAY, restoredTab(null))
        assertEquals(Tab.CALENDAR, restoredTab("EXAMS"))
        assertEquals(Tab.SUBJECTS, restoredTab("SUBJECTS"))
    }
    @Test fun progressBelongsToOneFile() {
        assertNull(progressFor("b", "a", 5uL, 10uL))
        assertNull(progressFor("a", "a", 0uL, 0uL))
        assertEquals(0.5f, progressFor("a", "a", 5uL, 10uL))
    }
    @Test fun schoolNewsUsesPublicationDateWithinEachPinGroup() {
        val posts = listOf("07/11/2026", "30/11/2026", "03/12/2026").map {
            uniffi.lumus_core.NoticeInfo(1800000000L, "Tin trường", "Bài đăng\nHọc vụ, $it", "", "")
        }
        assertEquals(posts.reversed(), posts.sortedWith(noticeOrder(emptySet())))
        assertEquals(listOf(posts[0], posts[2], posts[1]), posts.sortedWith(noticeOrder(setOf(posts[0]))))
    }

    @Test fun noticesKeepIndependentState() {
        val a = uniffi.lumus_core.NoticeInfo(9L, "Tin", "A", "https://x/a", "")
        val b = a.copy(link = "https://x/b")
        assertNotEquals(noticeKey(a), noticeKey(b))
        assertEquals(noticeKey(a), noticeKey(a.copy()))
    }
    @Test fun smallHoursNameTheNightBefore() {
        fun due(hour: Int, minute: Int) =
            LocalDateTime.of(2026, 12, 20, hour, minute).atZone(zone).toEpochSecond()
        assertEquals("tức 24:00 Thứ Bảy 19/12", nightNote(due(0, 0), zone))
        assertEquals("đêm Thứ Bảy 19/12, rạng Chủ Nhật", nightNote(due(1, 30), zone))
        assertEquals("đêm Thứ Bảy 19/12, rạng Chủ Nhật", nightNote(due(4, 59), zone))
        assertNull(nightNote(due(5, 0), zone))
        assertNull(nightNote(due(23, 59), zone))
    }
}
