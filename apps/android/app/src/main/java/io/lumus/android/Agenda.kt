package io.lumus.android

import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus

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

/** The next few items of one site whose submission state has not been asked yet. */
fun unchecked(items: List<Deadline>, now: Long, limit: Int = 4): Map<String, List<Deadline>> =
    items.filter { it.status == DeadlineStatus.PENDING && it.due >= now - 7 * 24 * 3600 }
        .sortedBy { it.due }
        .groupBy { it.site }
        .mapValues { (_, list) -> list.take(limit) }
