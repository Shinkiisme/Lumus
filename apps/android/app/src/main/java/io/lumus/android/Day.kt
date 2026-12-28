package io.lumus.android

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import java.time.LocalDate
import java.time.ZoneId
import uniffi.lumus_core.ChangeInfo
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.LessonInfo

// What Hôm nay shows for a day, kept apart from the views so it can be tested.

/** The week strip: seven days from today, so it always looks forward. */
fun stripDays(today: LocalDate): List<LocalDate> = List(7) { today.plusDays(it.toLong()) }

/** The day on screen; a pick that has slipped into the past falls back to today. */
fun shownDay(picked: Long?, today: LocalDate): LocalDate =
    picked?.let(LocalDate::ofEpochDay)?.takeIf { it in stripDays(today) } ?: today

/** The assignment that gets Nộp bài and Xem đề: the next one still open. Personal tasks have neither. */
fun nearestDeadline(items: List<Deadline>, now: Long): Deadline? =
    items.filter { it.site != PERSONAL && it.status != DeadlineStatus.SUBMITTED && it.due > now }.minByOrNull { it.due }

/** Open work of one day. Today also keeps last night's small-hours deadlines until morning. */
fun dueOn(items: List<Deadline>, date: LocalDate, now: Long, zone: ZoneId = ZoneId.systemDefault()): List<Deadline> {
    val open = items.filter { it.status != DeadlineStatus.SUBMITTED }.sortedBy { it.due }
    return if (date == java.time.Instant.ofEpochSecond(now).atZone(zone).toLocalDate()) splitTodayTomorrow(open, now, zone).first
    else open.filter { studyDay(it.due, zone) == date }
}

/** The word under a day of the strip: an exam first, then the open work, then a day off. */
fun dayMarker(exams: Int, due: Int, lessons: List<LessonInfo>): String = when {
    exams > 0 -> "Thi"
    due > 0 -> "$due bài"
    lessons.isNotEmpty() && lessons.all { it.off } -> "Nghỉ"
    else -> ""
}

sealed interface DayEntry {
    val at: Long

    data class Lesson(val lesson: LessonInfo) : DayEntry { override val at get() = lesson.start }
    data class Due(val deadline: Deadline) : DayEntry { override val at get() = deadline.due }
    data class Exam(val exam: ExamRow) : DayEntry { override val at get() = exam.at!! }
    data class Event(val event: GoogleEvent, override val at: Long) : DayEntry
}

fun timeline(lessons: List<LessonInfo>, due: List<Deadline>, exams: List<ExamRow>, events: List<DayEntry.Event>): List<DayEntry> =
    (lessons.map(DayEntry::Lesson) + due.map(DayEntry::Due) + exams.map(DayEntry::Exam) + events).sortedBy { it.at }

/** Where the now line goes: after everything that has started. */
fun nowIndex(starts: List<Long>, now: Long): Int = starts.count { it <= now }

/** Something on the day's clock. [end] is null when nobody knows when it is over (an exam). */
data class Busy(val start: Long, val end: Long?)

/** A free stretch ending where [until] starts. A running one already began, so it counts from now. */
data class Gap(val from: Long, val until: Long, val running: Boolean)

/** Stretches of an hour or more between items; overlaps merge, and nothing is free after an open end. */
fun freeGaps(items: List<Busy>, now: Long?): List<Gap> {
    val gaps = mutableListOf<Gap>()
    var end: Long? = null
    var open = false
    for (item in items.sortedBy { it.start }) {
        end?.let {
            val from = maxOf(it, now ?: it)
            if (!open && item.start - from >= 3600) gaps += Gap(from, item.start, from != it)
        }
        // A deadline is only a moment, so it cannot tell that an exam before it is over.
        if (item.end == null) open = true else if (item.end > item.start) open = false
        end = maxOf(end ?: 0, item.end ?: item.start)
    }
    return gaps
}

fun freeText(seconds: Long): String {
    // Rounded up like the time left on a deadline, so the two never disagree by a minute.
    val total = (seconds + 59) / 60
    return "Trống ${total / 60} giờ" + when (val minutes = total % 60) {
        0L -> ""
        30L -> " rưỡi"
        else -> " $minutes phút"
    }
}

/** The name of an earlier lesson that is still running when this one starts. */
fun clashWith(lesson: LessonInfo, lessons: List<LessonInfo>): String? =
    lessons.takeWhile { it !== lesson }.firstOrNull { !it.off && !lesson.off && it.end > lesson.start }?.name

/** The applied schedule change that this lesson already shows, matched on what the core writes in it. */
fun changeFor(lesson: LessonInfo, date: LocalDate, changes: List<ChangeInfo>): ChangeInfo? {
    val day = shortDate(date)
    return changes.firstOrNull { change ->
        val name = change.summary.substringBefore('\n')
        val what = change.summary.substringAfter('\n', "")
        change.applied && name == lesson.name && when {
            lesson.off -> what.startsWith("Nghỉ $day")
            lesson.note == "Học bù" -> what.startsWith("Học bù $day")
            lesson.note == "Đổi phòng" -> (what.startsWith("Đổi phòng") || what.startsWith("Học trực tuyến")) &&
                ("ngày $day" in what || "từ " in what)
            else -> false
        }
    }
}

/**
 * A day with nothing on it. It never says there is no work or class unless the source that would
 * know is connected.
 */
fun emptyDayText(courses: Boolean, timetable: Boolean, today: Boolean): String {
    val day = if (today) "Hôm nay" else "Ngày này"
    return when {
        courses && timetable -> "$day không có lịch học hay deadline nào."
        courses -> "$day không có deadline nào. Chưa có thời khoá biểu."
        timetable -> "$day không có buổi học nào. Chưa có deadline từ Courses."
        else -> NO_DATA
    }
}

const val NO_DATA = "Chưa có dữ liệu. Đăng nhập Courses để xem deadline của bạn."

/** Courses or Classroom can tell us about deadlines. */
internal val UiState.hasDeadlineSource: Boolean
    get() = sites.any { it.signedIn && it.enabled } || classroom.email.isNotEmpty()

internal val UiState.hasTimetable: Boolean
    get() = (portal?.fetched ?: 0L) > 0L || google.email.isNotEmpty()

fun contrast(a: Color, b: Color): Float {
    val (hi, lo) = listOf(a.luminance(), b.luminance()).sortedDescending()
    return (hi + 0.05f) / (lo + 0.05f)
}

/** "Bản nháp" reads as "bản nháp" once it follows a course name. */
fun joinDetails(first: String, vararg rest: String?): String =
    (listOf(first) + rest.filterNotNull().map { if (first.isEmpty()) it else it.replaceFirstChar(Char::lowercaseChar) })
        .filter { it.isNotBlank() }.joinToString(", ")
