package io.lumus.android

import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.PersonalTask

/** A titled run of deadlines on the home list. */
data class Section(val title: String, val items: List<Deadline>)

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

fun day(d: LocalDate): String = "${weekdays.getValue(d.dayOfWeek)}, ${d.format(dayMonth)}"

fun dueText(due: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    val t = Instant.ofEpochSecond(due).atZone(zone)
    return "${day(t.toLocalDate())} · ${t.format(clock)}"
}

fun statusText(s: DeadlineStatus): String = when (s) {
    DeadlineStatus.PENDING -> "Chưa kiểm tra"
    DeadlineStatus.OPEN -> "Chưa nộp"
    DeadlineStatus.DRAFT -> "Bản nháp"
    DeadlineStatus.SUBMITTED -> "Đã nộp"
    DeadlineStatus.UNKNOWN -> "Cần kiểm tra"
}

/**
 * Overdue work that is still not submitted from the last week comes first, then one section
 * per day. Older items, and past ones already handed in, are left out.
 */
fun sections(items: List<Deadline>, now: Long, zone: ZoneId = ZoneId.systemDefault()): List<Section> {
    val today = Instant.ofEpochSecond(now).atZone(zone).toLocalDate()
    val week = 7 * 24 * 3600
    val overdue = items.filter {
        it.due in (now - week) until now && it.status != DeadlineStatus.SUBMITTED
    }
    val coming = items.filter { it.due >= now }.groupBy {
        Instant.ofEpochSecond(it.due).atZone(zone).toLocalDate()
    }
    val result = mutableListOf<Section>()
    if (overdue.isNotEmpty()) result += Section("Quá hạn", overdue.sortedBy { it.due })
    for ((date, list) in coming.toSortedMap()) {
        val title = when (date) {
            today -> "Hôm nay"
            today.plusDays(1) -> "Ngày mai"
            else -> day(date)
        }
        result += Section(title, list.sortedBy { it.due })
    }
    return result
}

const val PERSONAL = "personal"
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
        description = t.note, page = "", links = emptyList(),
    )
}

/** A deadline before 05:00 belongs to the night before, as on the desktop. */
fun studyDay(at: Long, zone: ZoneId = ZoneId.systemDefault()): LocalDate {
    val t = Instant.ofEpochSecond(at).atZone(zone)
    return if (t.hour < 5) t.toLocalDate().minusDays(1) else t.toLocalDate()
}

fun countdown(at: Long, now: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    val days = java.time.temporal.ChronoUnit.DAYS.between(
        Instant.ofEpochSecond(now).atZone(zone).toLocalDate(),
        Instant.ofEpochSecond(at).atZone(zone).toLocalDate(),
    )
    return if (days == 0L) "Hôm nay" else "Còn $days ngày"
}

fun clockText(at: Long, zone: ZoneId = ZoneId.systemDefault()): String =
    Instant.ofEpochSecond(at).atZone(zone).format(clock)

fun longDay(d: LocalDate): String = "${weekdays.getValue(d.dayOfWeek)}, ${d.dayOfMonth} tháng ${d.monthValue}"

/** The next few items of one site whose submission state has not been asked yet. */
fun unchecked(items: List<Deadline>, now: Long, limit: Int = 4): Map<String, List<Deadline>> =
    items.filter { it.status == DeadlineStatus.PENDING && it.due >= now - 7 * 24 * 3600 }
        .sortedBy { it.due }
        .groupBy { it.site }
        .mapValues { (_, list) -> list.take(limit) }
