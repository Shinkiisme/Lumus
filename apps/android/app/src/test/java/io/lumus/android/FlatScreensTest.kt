package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.NoticeInfo

class FlatScreensTest {
    private fun exam(key: String, at: Long?) =
        ExamRow(key, key, "Cuối kỳ", at, "", "", false, false, false, false, emptyList(), "", null)

    @Test fun upcomingExamsAreTheNextFewStillToCome() {
        val rows = listOf(exam("past", 5), exam("c", 30), exam("waiting", null), exam("a", 11), exam("d", 40), exam("b", 20))
        assertEquals(listOf("a", "b", "c"), upcomingExams(rows, 10).map { it.key })
    }

    @Test fun monthCellSaysExamThenOpenWorkThenDot() {
        fun due(status: DeadlineStatus) = CalendarItem(
            0, CalendarKind.Due, "d",
            deadline = Deadline("fit", 1uL, false, false, "Bài", "Môn", 0, status, "", "", emptyList(), null),
        )
        val open = due(DeadlineStatus.OPEN)
        assertEquals("Thi", calendarNote(listOf(open, CalendarItem(0, CalendarKind.Exam, "e", exam = exam("e", 0)))))
        assertEquals("2 bài", calendarNote(listOf(open, open, due(DeadlineStatus.SUBMITTED))))
        assertEquals("•", calendarNote(listOf(CalendarItem(0, CalendarKind.Class, "c"))))
        assertEquals("", calendarNote(listOf(due(DeadlineStatus.SUBMITTED))))
    }

    @Test fun noticesWaitingOutUndoAreHiddenAndTypeFilters() {
        val a = NoticeInfo(1, "Tin trường", "A", "a", "")
        val b = NoticeInfo(2, "Bài tập mới", "B", "b", "")
        assertEquals(listOf(b), shownNotices(listOf(a, b), setOf(a)))
        assertEquals(listOf(a), shownNotices(listOf(a, b), emptySet(), "Tin trường"))
    }

    @Test fun newsDeadlineComesOnlyFromAnOpenReminderForThatPost() {
        val task = blankTask("23:59 30/12/2026").copy(source = "https://x/1")
        assertEquals(parseDue(task.due), knownDue("https://x/1", listOf(task)))
        assertEquals(null, knownDue("https://x/2", listOf(task)))
        assertEquals(null, knownDue("https://x/1", listOf(task.copy(done = true))))
    }
}
