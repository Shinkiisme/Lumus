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

/** The task due next, which Deadline draws as a block. */
fun nearestOpen(items: List<Deadline>, now: Long): Deadline? =
    items.filter { it.status != DeadlineStatus.SUBMITTED && it.due > now }.minByOrNull { it.due }

/** Open work of one day. Today also keeps last night's small-hours deadlines until morning. */
fun dueOn(items: List<Deadline>, date: LocalDate, now: Long, zone: ZoneId = ZoneId.systemDefault()): List<Deadline> {
    val open = items.filter { it.status != DeadlineStatus.SUBMITTED }.sortedBy { it.due }
    return if (date == java.time.Instant.ofEpochSecond(now).atZone(zone).toLocalDate()) splitTodayTomorrow(open, now, zone).first
    else open.filter { studyDay(it.due, zone) == date }
}

/** A class or an exam of one day, as Hôm nay draws it. */
data class DayBlock(val lesson: LessonInfo?, val exam: ExamRow?) {
    val start: Long get() = lesson?.start ?: exam!!.at!!
    // An exam has no known end; two hours later it no longer counts as coming.
    val end: Long get() = lesson?.end ?: (exam!!.at!! + 2 * 3600)
    val off: Boolean get() = lesson?.off == true
}

/** Classes and exams that have not ended, in start order. */
fun blocksToCome(lessons: List<LessonInfo>, exams: List<ExamRow>, now: Long): List<DayBlock> =
    (lessons.map { DayBlock(it, null) } + exams.map { DayBlock(null, it) }).filter { it.end > now }.sortedBy { it.start }

/** The marker's words and how much of the wait is behind, from 0 to 1. */
data class Marker(val text: String, val progress: Float)

private fun minutesText(minutes: Long): String = when {
    minutes < 60 -> "$minutes phút"
    minutes % 60 == 0L -> "${minutes / 60} giờ"
    else -> "${minutes / 60} giờ ${minutes % 60} phút"
}

/** Before a class the line fills over its last hour; during it, over the class itself. */
fun classMarker(start: Long, end: Long, now: Long): Marker {
    val running = now >= start
    val left = ((if (running) end else start) - now + 59) / 60
    val progress = if (running) (now - start).toFloat() / (end - start) else 1 - left / 60f
    return Marker("Còn ${minutesText(left)}", progress.coerceIn(0f, 1f))
}

/** How long the nearest assignment still has, in its largest whole unit; the line fills over a day. */
fun taskMarker(due: Long, now: Long): Marker {
    val minutes = (due - now + 59) / 60
    val text = when {
        minutes < 60 -> "Còn $minutes phút"
        minutes < 24 * 60 -> "Còn ${minutes / 60} giờ"
        else -> "Còn ${minutes / (24 * 60)} ngày"
    }
    return Marker(text, (1 - minutes / (24 * 60f)).coerceIn(0f, 1f))
}

/** Where the time stands on overdue work: how late it is. */
fun lateText(due: Long, now: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    fun date(at: Long) = java.time.Instant.ofEpochSecond(at).atZone(zone).toLocalDate()
    return when (val days = java.time.temporal.ChronoUnit.DAYS.between(date(due), date(now))) {
        0L -> "Quá hạn"
        1L -> "Hôm qua"
        else -> "$days ngày trước"
    }
}

/** "hôm nay", "ngày mai" or the day itself, as it follows a clock time. */
fun dayWords(date: LocalDate, today: LocalDate): String = when (date) {
    today -> "hôm nay"
    today.plusDays(1) -> "ngày mai"
    else -> "${weekday(date).replaceFirstChar(Char::lowercaseChar)}, ${date.dayOfMonth} tháng ${date.monthValue}"
}

private val changed = Regex("""^(\D+?) (\d{1,2})/(\d{1,2})(?:, (\d{2}:\d{2})(?:(?:–| đến )(\d{2}:\d{2}))?)?(?:(?:,| →) (.+))?$""")

/**
 * The title and second line of a change waiting for a decision, read from what the core writes:
 * the course on the first line, then "Học bù 29/12, 13:00–15:30, F104".
 */
fun changeCard(summary: String, today: LocalDate, twoCampuses: Boolean = false): Pair<String, String> {
    val name = summary.substringBefore('\n')
    val what = summary.substringAfter('\n', "")
    val m = changed.matchEntire(what) ?: return name to what
    val (verb, day, month, from, to, place) = m.destructured
    // The core leaves the year out: the change is for the date nearest today.
    val date = runCatching {
        listOf(-1, 0, 1).map { LocalDate.of(today.year + it, month.toInt(), day.toInt()) }
            .minBy { kotlin.math.abs(it.toEpochDay() - today.toEpochDay()) }
    }.getOrNull() ?: return name to what
    val title = verb.removeSuffix(" ngày").removeSuffix(" từ")
    val time = when {
        from.isEmpty() -> null
        to.isEmpty() -> from
        else -> "$from đến $to"
    }
    val line = listOfNotNull(
        // "Đổi phòng từ 08/01" is that lesson of every week.
        (if (verb.endsWith(" từ")) "Từ " else "") + weekday(date) + if (time == null) ", ${date.dayOfMonth} tháng ${date.monthValue}" else "",
        time,
        roomLine(place, twoCampuses),
    ).joinToString(", ")
    return "$title $name" to line
}

private val campuses = mapOf("LT" to "Linh Trung", "NVC" to "Nguyễn Văn Cừ")
private val campusMark = Regex("""^(.*?)(?: \((LT|NVC)\)|, (LT|NVC))$""")

/** The core writes a room as "F206 (LT)": the room itself, and the campus it names, if any. */
fun splitRoom(place: String): Pair<String, String?> {
    val m = campusMark.matchEntire(place) ?: return place to null
    return m.groupValues[1] to campuses.getValue(m.groupValues[2].ifEmpty { m.groupValues[3] })
}

internal fun lessonRoom(place: String): String {
    val (room, campus) = splitRoom(place)
    return listOfNotNull(roomText(room).ifEmpty { null }, campus?.let { "cơ sở $it" })
        .joinToString(", ").replaceFirstChar(Char::uppercaseChar)
}

internal fun roomLine(place: String, twoCampuses: Boolean): String? {
    val (room, campus) = splitRoom(place)
    return listOfNotNull(roomText(room).ifEmpty { null }, campus.takeIf { twoCampuses }).joinToString(", ").ifEmpty { null }
}

// The core also sends ready-made schedule lines to the inbox and Android notifications.
// Keep the stored text intact for grouping, source quotes and links.
private val timeSpan = Regex("""(\d{1,2}:\d{2})[ ]*[–-][ ]*(\d{1,2}:\d{2})""")
private val roomAfterTime = Regex("""(\d{1,2}:\d{2})[, ]+(?:phòng )?([A-Z][A-Z0-9.\-]*\d[A-Z0-9.\-]*)(?= |,|$)""")
private val campusSuffix = Regex(""" (?:\((LT|NVC)\))|, (LT|NVC)\b""")

internal fun scheduleText(line: String, twoCampuses: Boolean): String {
    val span = timeSpan.replace(line, "$1 đến $2")
    val room = roomAfterTime.replace(span, "$1, phòng $2")
    return campusSuffix.replace(room) {
        val campus = it.groupValues[1].ifEmpty { it.groupValues[2] }
        if (twoCampuses) ", ${campuses.getValue(campus)}" else ""
    }
}

/** Only a timetable spread over both campuses needs to say which one a class is on. */
fun onTwoCampuses(lessons: List<LessonInfo>): Boolean = lessons.mapNotNull { splitRoom(it.room).second }.distinct().size > 1

/** The room a moved class was in, from the same class on a day that was left alone. */
fun formerRoom(lesson: LessonInfo, all: List<LessonInfo>): String? {
    if (lesson.note != "Đổi phòng") return null
    val week = 7 * 86_400L
    return all.firstOrNull {
        it.note.isEmpty() && it.code == lesson.code && it.group == lesson.group && it.kind == lesson.kind &&
            (it.start - lesson.start) % week == 0L && it.room != lesson.room && it.room.isNotEmpty()
    }?.room?.let { splitRoom(it).first }
}

/** A finished class shrinks to one line; a cancelled one is already flat. */
fun lessonEnded(l: LessonInfo, now: Long): Boolean = !l.off && now >= l.end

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
            lesson.note == "Đổi lịch" -> what.startsWith("Buổi ") || what.startsWith("Các buổi từ ")
            else -> false
        }
    }
}

/** One card for each school notice, whatever number of classes it changes; any other change has its own. */
fun changeCards(changes: List<ChangeInfo>): List<ChangeInfo> =
    changes.distinctBy { if (it.notice.isEmpty()) it.id else "${it.notice} ${it.applied}" }

/** The lines a card shows before it is opened. */
fun cardLines(lines: List<String>, shown: Int = 4): String =
    if (lines.size <= shown + 1) lines.joinToString("\n")
    else (lines.take(shown) + "và ${lines.size - shown} mục nữa").joinToString("\n")

internal val ChangeInfo.isNotice: Boolean get() = onlyRead || lines.size > 1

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
