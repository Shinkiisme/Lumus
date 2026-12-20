package io.lumus.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.ZoneId
import java.time.temporal.ChronoUnit
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.ExamRow

/** The desktop's status filters on Deadline, in its order. */
enum class StatusFilter { OPEN, DRAFT, SUBMITTED, UNKNOWN }

/** Which filter a deadline falls under; unchecked items count as "needs checking", as on the desktop. */
fun bucket(d: Deadline): StatusFilter = when (d.status) {
    DeadlineStatus.OPEN -> StatusFilter.OPEN
    DeadlineStatus.DRAFT -> StatusFilter.DRAFT
    DeadlineStatus.SUBMITTED -> StatusFilter.SUBMITTED
    DeadlineStatus.PENDING, DeadlineStatus.UNKNOWN -> StatusFilter.UNKNOWN
}

fun StatusFilter.label(personal: Boolean): String = when (this) {
    StatusFilter.OPEN -> if (personal) "Cần làm" else "Chưa nộp"
    StatusFilter.DRAFT -> "Bản nháp"
    StatusFilter.SUBMITTED -> "Đã xong"
    StatusFilter.UNKNOWN -> "Cần kiểm tra"
}

fun filterByStatus(items: List<Deadline>, filter: StatusFilter?): List<Deadline> =
    if (filter == null) items else items.filter { bucket(it) == filter }

/** A filter is offered when something has that status, or while it is on. */
fun statusCounts(items: List<Deadline>, active: StatusFilter?): Map<StatusFilter, Int> =
    StatusFilter.entries.associateWith { f -> items.count { bucket(it) == f } }.filter { (f, n) -> n > 0 || f == active }

@Composable
fun StatusFilters(items: List<Deadline>, active: StatusFilter?, onChange: (StatusFilter?) -> Unit) {
    val personal = items.any { it.site == PERSONAL }
    FlowRow(
        Modifier.padding(top = 8.dp, bottom = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        for ((f, n) in statusCounts(items, active)) {
            val selected = f == active
            FilterChip(
                selected = selected,
                onClick = { onChange(if (selected) null else f) },
                label = { Text(f.label(personal) + " · $n") },
                leadingIcon = if (f == StatusFilter.SUBMITTED) {
                    { Icon(icon("done"), null, Modifier.size(16.dp)) }
                } else null,
                colors = lumusFilterChipColors(),
                border = lumusFilterChipBorder(selected),
            )
        }
    }
}

/** One line of "Làm trước cho tuần này": open work or the nearest exam, with days left. */
data class AheadRow(val at: Long, val deadline: Deadline?, val exam: ExamRow?, val days: Long)

private const val AHEAD_ROWS = 3

/** Show second-week work only if the first week is clear. Include the nearest exam in either week. */
fun weekAhead(
    items: List<Deadline>,
    exams: List<ExamRow>,
    today: LocalDate,
    zone: ZoneId = ZoneId.systemDefault(),
): List<AheadRow> {
    fun days(at: Long) = ChronoUnit.DAYS.between(today, studyDay(at, zone))
    val upcoming = items.filter { it.status != DeadlineStatus.SUBMITTED }
        .map { AheadRow(it.due, it, null, days(it.due)) }
        .filter { it.days in 2..14 }
    val work = upcoming.filter { it.days <= 7 }.ifEmpty { upcoming }
        .sortedBy { it.at }.take(AHEAD_ROWS)
    val exam = exams.filter { it.at != null && days(it.at!!) in 2..14 }.minByOrNull { it.at!! }
        ?.let { AheadRow(it.at!!, null, it, days(it.at!!)) }
    return (work + listOfNotNull(exam)).sortedBy { it.at }
}

fun daysLeft(days: Long): String = "Còn $days ngày"

fun showTomorrowLessons(lessonsTodayEmpty: Boolean, lessonsTomorrowNotEmpty: Boolean): Boolean =
    lessonsTodayEmpty && lessonsTomorrowNotEmpty

fun aheadHeading(free: Boolean, week: List<AheadRow>): String =
    if (free && week.none { it.days > 7 }) "Làm trước cho tuần này" else "Sắp tới"
