package io.lumus.android

import java.time.*
import org.junit.Assert.*
import org.junit.Test

class CalendarTest {

    @Test fun calendarEdges() {
        val leap = LocalDate.of(2024, 2, 29)
        assertEquals(LocalDate.of(2024, 1, 29), visibleDays(leap, true).first())
        assertEquals(LocalDate.of(2024, 3, 3), visibleDays(leap, true).last())
        assertEquals(LocalDate.of(2024, 12, 30), visibleDays(LocalDate.of(2025, 1, 1), false).first())
        assertEquals(42, visibleDays(LocalDate.of(2026, 3, 1), true).size)
    }
    @Test fun simultaneousEventsWithoutPortal() {
        val events = listOf(CalendarItem(100L, CalendarKind.Exam, "a"), CalendarItem(100L, CalendarKind.Due, "b"))
        assertEquals(2, eventsByDay(events, ZoneOffset.UTC).values.single().size)
    }

    @Test fun markersAreDistinctAndIgnoreCancelledClasses() {
        val exam = CalendarItem(100L, CalendarKind.Exam, "a")
        val lesson = CalendarItem(101L, CalendarKind.Class, "b")
        val due = CalendarItem(102L, CalendarKind.Due, "c")
        val off = lesson.copy(lesson = uniffi.lumus_core.LessonInfo(
            code = "MTH10001",
            name = "A", details = "", kind = "", group = "", room = "", note = "",
            start = 101L, end = 110L, off = true,
        ))
        assertEquals(listOf(CalendarKind.Class, CalendarKind.Due, CalendarKind.Exam),
            markers(listOf(exam, lesson, due, lesson)))
        assertEquals(listOf(CalendarKind.Due), markers(listOf(off, due)))
        assertTrue(markers(listOf(off)).isEmpty())
        val ui = UiState(week = listOf(uniffi.lumus_core.LessonDay("2027-01-04", listOf(off.lesson!!))))
        assertTrue(calendarEvents(ui).values.flatten().isEmpty())
        assertEquals(1, calendarEvents(ui, showOff = true).values.flatten().size)
    }
}
