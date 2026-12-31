package io.lumus.android

import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.PersonalTask

data class Section(val title: String, val items: List<Deadline>, val date: LocalDate)

private val weekdays = mapOf(
    DayOfWeek.MONDAY to "Thứ Hai",
    DayOfWeek.TUESDAY to "Thứ Ba",
    DayOfWeek.WEDNESDAY to "Thứ Tư",
    DayOfWeek.THURSDAY to "Thứ Năm",
    DayOfWeek.FRIDAY to "Thứ Sáu",
    DayOfWeek.SATURDAY to "Thứ Bảy",
    DayOfWeek.SUNDAY to "Chủ Nhật",
)
private val dayMonth = DateTimeFormatter.ofPattern("dd/MM")
private val clock = DateTimeFormatter.ofPattern("HH:mm")

fun weekday(d: LocalDate): String = weekdays.getValue(d.dayOfWeek)

fun day(d: LocalDate): String = "${weekday(d)}, ${d.format(dayMonth)}"

fun shortDate(d: LocalDate): String = d.format(dayMonth)

fun dueText(due: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    val t = Instant.ofEpochSecond(due).atZone(zone)
    return "${day(t.toLocalDate())} lúc ${t.format(clock)}"
}

/** A deadline in the small hours reads as that day's evening, so say which night it ends. */
fun nightNote(due: Long, zone: ZoneId = ZoneId.systemDefault()): String? {
    val t = Instant.ofEpochSecond(due).atZone(zone)
    if (t.hour >= 5) return null
    val before = t.toLocalDate().minusDays(1)
    val night = weekday(before)
    val date = shortDate(before)
    return if (t.hour == 0 && t.minute == 0) {
        "tức 24:00 $night $date"
    } else {
        "đêm $night $date, rạng ${weekday(t.toLocalDate())}"
    }
}

fun syncText(at: Long, now: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    val updated = Instant.ofEpochSecond(at).atZone(zone)
    val today = Instant.ofEpochSecond(now).atZone(zone).toLocalDate()
    val date = if (updated.toLocalDate() == today) "" else " ngày ${dateText(at, zone)}"
    return "Cập nhật lúc ${clockText(at, zone)}$date"
}

/** Keep inline instructions and remove only URLs already offered as a separate action. */
fun detailDescription(d: Deadline): String {
    if (d.anchors != null) return d.description
    val links = d.links.map { it.url }.toSet()
    return d.description.lineSequence().filterNot { it.trim() in links }.joinToString("\n").trim()
}

fun statusText(s: DeadlineStatus): String = when (s) {
    DeadlineStatus.PENDING -> "Chưa kiểm tra"
    DeadlineStatus.OPEN -> "Chưa nộp"
    DeadlineStatus.DRAFT -> "Bản nháp"
    DeadlineStatus.SUBMITTED -> "Đã nộp"
    DeadlineStatus.UNKNOWN -> "Cần kiểm tra"
}

fun sections(items: List<Deadline>, now: Long, zone: ZoneId = ZoneId.systemDefault(), includeDoneToday: Boolean = false): List<Section> {
    val today = Instant.ofEpochSecond(now).atZone(zone).toLocalDate()
    val coming = items.filter {
        // Overdue work that was never handed in stays, and sorts first.
        it.due > now || it.status != DeadlineStatus.SUBMITTED || (includeDoneToday && it.status == DeadlineStatus.SUBMITTED && studyDay(it.due, zone) == studyDay(now, zone))
    }.groupBy {
        Instant.ofEpochSecond(it.due).atZone(zone).toLocalDate()
    }
    val result = mutableListOf<Section>()
    for ((date, list) in coming.toSortedMap()) {
        val title = when (date) {
            today -> "Hôm nay"
            today.plusDays(1) -> "Ngày mai"
            else -> weekday(date)
        }
        result += Section(title, list.sortedBy { it.due }, date)
    }
    return result
}

const val PERSONAL = "personal"
const val CLASSROOM = "classroom"
internal fun canSubmit(site: String, quiz: Boolean) = !quiz && site != PERSONAL && site != CLASSROOM

private val typedDue = DateTimeFormatter.ofPattern("HH:mm dd/MM/yyyy")

/** When a personal task is due, as typed (hh:mm dd/mm/yyyy), or null when it does not parse. */
fun parseDue(text: String, zone: ZoneId = ZoneId.systemDefault()): Long? = try {
    java.time.LocalDateTime.parse(text, typedDue).atZone(zone).toEpochSecond()
} catch (_: java.time.format.DateTimeParseException) {
    null
}

/** Personal tasks join the deadline list the way the desktop shows them. */
fun asDeadline(t: PersonalTask): Deadline? = parseDue(t.due)?.let { due ->
    Deadline(
        site = PERSONAL, id = t.id, team = false, quiz = false, title = t.title, course = t.course,
        due = due, status = if (t.done) DeadlineStatus.SUBMITTED else DeadlineStatus.OPEN,
        description = t.note, page = "", links = emptyList(), real = null,
    )
}

/** A deadline before 05:00 belongs to the night before, as on the desktop. */
fun studyDay(at: Long, zone: ZoneId = ZoneId.systemDefault()): LocalDate {
    val t = Instant.ofEpochSecond(at).atZone(zone)
    return if (t.hour < 5) t.toLocalDate().minusDays(1) else t.toLocalDate()
}

/**
 * Splits open work into Today and Ngày mai. Days follow the calendar, so after midnight Ngày mai
 * still means the date shown beside it; last night's deadlines (before 05:00) stay in Today until morning.
 */
fun splitTodayTomorrow(open: List<Deadline>, now: Long, zone: ZoneId = ZoneId.systemDefault()): Pair<List<Deadline>, List<Deadline>> {
    val today = Instant.ofEpochSecond(now).atZone(zone).toLocalDate()
    val night = studyDay(now, zone)
    val tomorrow = today.plusDays(1)
    return open.filter { studyDay(it.due, zone).let { d -> d == today || d == night } } to
        open.filter { studyDay(it.due, zone) == tomorrow }
}

/** Keep tonight’s early deadlines visible after midnight, with their actual date. */
fun agendaDay(at: Long, today: LocalDate, zone: ZoneId = ZoneId.systemDefault()): LocalDate {
    val date = Instant.ofEpochSecond(at).atZone(zone).toLocalDate()
    return if (date == today) date else studyDay(at, zone)
}

fun countdown(at: Long, now: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    val days = java.time.temporal.ChronoUnit.DAYS.between(
        Instant.ofEpochSecond(now).atZone(zone).toLocalDate(),
        Instant.ofEpochSecond(at).atZone(zone).toLocalDate(),
    )
    return when {
        days < 0 -> "Đã qua"
        days == 0L -> "Hôm nay"
        else -> "Còn $days ngày"
    }
}

/** The desktop's countdown for a deadline: only on its own day (or night), and "Đã quá hạn" once past. */
fun remaining(d: Deadline, now: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    if (d.status == DeadlineStatus.SUBMITTED) return ""
    if (d.due <= now) return "Đã quá hạn"
    val due = Instant.ofEpochSecond(d.due).atZone(zone)
    val tonight = due.hour < 5 && d.due - now < 86_400
    if (due.toLocalDate() != Instant.ofEpochSecond(now).atZone(zone).toLocalDate() && !tonight) return ""
    val mins = (d.due - now + 59) / 60
    return if (mins < 60) "Còn $mins phút" else "Còn ${mins / 60} giờ ${mins % 60} phút"
}

fun todayRemaining(d: Deadline, now: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    if (d.status == DeadlineStatus.SUBMITTED) return ""
    val current = remaining(d, now, zone)
    if (current.isNotEmpty()) return current
    val deltaSeconds = d.due - now
    return if (deltaSeconds < 48L * 3600) {
        "Còn ${((deltaSeconds / 60 + 30) / 60).coerceAtLeast(1)} giờ"
    } else {
        daysLeft(ChronoUnit.DAYS.between(Instant.ofEpochSecond(now).atZone(zone).toLocalDate(), studyDay(d.due, zone)))
    }
}

fun clockText(at: Long, zone: ZoneId = ZoneId.systemDefault()): String =
    Instant.ofEpochSecond(at).atZone(zone).format(clock)

fun dateText(at: Long, zone: ZoneId = ZoneId.systemDefault()): String =
    Instant.ofEpochSecond(at).atZone(zone).format(DateTimeFormatter.ofPattern("dd/MM/yyyy"))

fun longDay(d: LocalDate): String = "${weekdays.getValue(d.dayOfWeek)}, ${d.dayOfMonth} tháng ${d.monthValue}"

/** The next few items of one site whose submission state has not been asked yet. */
fun unchecked(items: List<Deadline>, now: Long, limit: Int = 4): Map<String, List<Deadline>> =
    items.filter { it.site != CLASSROOM && it.status == DeadlineStatus.PENDING && it.due > now }
        .sortedBy { it.due }
        .groupBy { it.site }
        .mapValues { (_, list) -> list.take(limit) }

fun searchKey(value: String): String =
    java.text.Normalizer.normalize(value.trim().lowercase(), java.text.Normalizer.Form.NFD)
        .replace(Regex("\\p{M}+"), "").replace('đ', 'd')

fun byCourse(items: List<Deadline>): Map<Pair<String, String>, List<Deadline>> =
    items.sortedBy { it.due }.groupBy { it.site to if (it.site == PERSONAL) "Việc riêng" else it.course }
