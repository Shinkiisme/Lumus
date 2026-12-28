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

/**
 * Stretches of an hour or more that follow a class or event. A deadline is only a moment: nothing is
 * free after one, and a running stretch that ends at one says nothing its time left does not. An
 * exam has no known end, so nothing is free after it until a later class or event is over.
 */
fun freeGaps(items: List<Busy>, now: Long?): List<Gap> {
    val gaps = mutableListOf<Gap>()
    var end: Long? = null
    var open = false
    var afterBlock = false
    for (item in items.sortedWith(compareBy<Busy> { it.start }.thenBy { it.end == it.start })) {
        val moment = item.end == item.start
        end?.let {
            val from = maxOf(it, now ?: it)
            val running = from != it
            if (!open && afterBlock && item.start - from >= 3600 && !(running && moment)) gaps += Gap(from, item.start, running)
        }
        if (item.end == null) open = true else if (!moment) open = false
        val last = item.end ?: item.start
        val before = end
        if (before == null || last > before) {
            end = last
            afterBlock = !moment
        } else if (last == before && !moment) afterBlock = true
    }
    return gaps
}

/** Rounded down to the half hour, so it never promises more than there is. */
fun freeText(seconds: Long): String {
    val halves = seconds / 1800
    return "Trống ${halves / 2} giờ" + if (halves % 2 == 1L) " rưỡi" else ""
}

/** A finished class shrinks to one line; a cancelled one is already flat. */
fun lessonEnded(l: LessonInfo, now: Long): Boolean = !l.off && now >= l.end

/** Ngày mai spells out its classes once today has none left. */
fun listsTomorrow(today: List<LessonInfo>, tomorrow: List<LessonInfo>, now: Long): Boolean =
    tomorrow.isNotEmpty() && today.none { !it.off && it.end > now }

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
