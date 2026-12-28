package io.lumus.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.InputChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus

private const val BY_COURSE = "Nhóm theo môn"

/** What Lọc has switched on, each shown as a chip that can be removed. */
fun filterChips(status: StatusFilter?, grouped: Boolean, personal: Boolean): List<String> =
    listOfNotNull(status?.label(personal), BY_COURSE.takeIf { grouped })

/** The weekday as the date column writes it: "Thứ 2", "CN". */
fun shortWeekday(date: LocalDate): String = if (date.dayOfWeek.value == 7) "CN" else "Thứ ${date.dayOfWeek.value + 1}"

/** The first date of another month than the one before it says which. */
fun monthNote(date: LocalDate, before: LocalDate): String? =
    if (date.year == before.year && date.month == before.month) null else "thg ${date.monthValue}"

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DeadlinesTab(
    ui: UiState,
    modifier: Modifier,
    model: LumusModel,
    list: LazyListState,
    filtering: Boolean,
    closeFilter: () -> Unit,
) {
    val now = now()
    val today = dayOf(now)
    val app = LocalContext.current.applicationContext as LumusApp
    var grouped by remember { mutableStateOf(app.deadlineGrouped) }
    var status by remember { mutableStateOf(app.deadlineStatus) }
    // A new filter starts at the top, where its chip is.
    fun group(on: Boolean) { grouped = on; if (!ui.sample) app.deadlineGrouped = on; list.requestScrollToItem(0) }
    fun pick(filter: StatusFilter?) { status = filter; if (!ui.sample) app.deadlineStatus = filter; list.requestScrollToItem(0) }
    val query = searchKey(ui.query.orEmpty())
    val found = remember(ui.agenda, ui.personal, ui.completed, now, query) {
        allDeadlines(ui, now).filter { query.isEmpty() || query in searchKey("${it.title} ${it.course}") }
    }
    val sections = remember(found, status, now) {
        val rows = if (status == null) found.filterNot { it.status == DeadlineStatus.SUBMITTED }
            else filterByStatus(found, status)
        sections(rows, now, includeDoneToday = status == StatusFilter.SUBMITTED)
    }
    val courses = remember(sections, grouped) { if (grouped) byCourse(sections.flatMap { it.items }) else emptyMap() }
    val upcoming = remember(found, now) {
        found.filter { it.status != DeadlineStatus.SUBMITTED || it.due > now || (it.status == DeadlineStatus.SUBMITTED && studyDay(it.due) == studyDay(now)) }
    }
    val personal = upcoming.any { it.site == PERSONAL }

    if (filtering) ChoiceSheet("Lọc", closeFilter) {
        item("all") { ChoiceRow("Tất cả bài chưa xong", status == null) { pick(null) } }
        for ((f, n) in statusCounts(upcoming, status)) {
            item(f.name) { ChoiceRow(f.label(personal), status == f, count = "$n") { pick(f) } }
        }
        item("group") {
            Hairline(Modifier.padding(vertical = 8.dp))
            Row(
                Modifier.fillMaxWidth().toggleable(grouped, role = Role.Switch) { group(it) }
                    .heightIn(min = 56.dp).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(BY_COURSE, Modifier.weight(1f))
                Switch(grouped, null)
            }
        }
    }

    PullToRefreshBox(isRefreshing = ui.loading || ui.classroomBusy, onRefresh = { model.refresh() }, modifier = modifier) {
        LazyColumn(Modifier.fillMaxSize().page(), list, PaddingValues(bottom = 96.dp)) {
            val chips = filterChips(status, grouped, personal)
            if (chips.isNotEmpty()) item(key = "chips") {
                FlowRow(Modifier.padding(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (chip in chips) InputChip(
                        selected = true,
                        onClick = { if (chip == BY_COURSE) group(false) else pick(null) },
                        label = { Text(chip) },
                        trailingIcon = { Icon(icon("close"), "Bỏ lọc", Modifier.size(16.dp)) },
                    )
                }
            }
            if (pendingSignInSites(ui.sites).isNotEmpty() && sections.isNotEmpty()) item(key = "sign-in") {
                Column(Modifier.padding(horizontal = Edge).padding(bottom = 12.dp)) { SignInLines(ui, model) }
            }
            val problems = listOfNotNull(
                ui.classroom.error.ifBlank { null },
                "Một số bài kiểm tra chưa tải được.".takeIf { ui.agenda?.quizMissing == true },
            )
            if (problems.isNotEmpty()) item(key = "problems") {
                Column(Modifier.padding(horizontal = Edge).padding(bottom = 8.dp)) {
                    for (p in problems) Text(p, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error)
                }
            }

            if (sections.isEmpty() && !ui.loading) item(key = "empty") {
                val filtered = query.isNotEmpty() || status != null
                val noSource = !ui.hasDeadlineSource && !filtered && ui.sites.any { it.enabled }
                Column(Modifier.padding(horizontal = Edge, vertical = 24.dp)) {
                    Text(
                        if (noSource) NO_DATA else deadlinesEmptyText(ui.sites, filtered),
                        style = MaterialTheme.typography.bodyLarge,
                    )
                    if (!filtered) SignInLines(ui, model) { null }
                }
            }

            if (grouped) {
                for ((key, rows) in courses) {
                    item(key = "course-${key.first}-${key.second}") {
                        Hairline(Modifier.padding(horizontal = Edge))
                        Text(
                            if (key.first == PERSONAL) key.second else "${key.second} (${key.first.uppercase()})",
                            Modifier.padding(start = Edge, end = Edge, top = 14.dp).semantics { heading() },
                            style = MaterialTheme.typography.titleSmall,
                        )
                    }
                    itemsIndexed(rows, key = { _, d -> d.site + "-" + d.id }) { _, d ->
                        ListRow(d, ui, model, now, today, monthNote(dayOf(d.due), today), showDate = true, showCourse = false, Modifier.animateItem())
                    }
                }
            } else for ((index, section) in sections.withIndex()) {
                val month = monthNote(section.date, sections.getOrNull(index - 1)?.date ?: today)
                itemsIndexed(section.items, key = { _, d -> d.site + "-" + d.id }) { i, d ->
                    Column(Modifier.animateItem()) {
                        if (i == 0) Hairline(Modifier.padding(horizontal = Edge))
                        ListRow(d, ui, model, now, today, month, showDate = i == 0, showCourse = true)
                        if (i == section.items.lastIndex) Box(Modifier.padding(bottom = 6.dp))
                    }
                }
            }

            // Where this list came from, out of the way of the work itself.
            val courseSync = ui.agenda?.synced?.takeIf { it > 0 && ui.sites.any { s -> s.signedIn && s.enabled } }
            val updated = listOfNotNull(
                courseSync?.let { "Courses: ${syncText(it, now).replaceFirstChar(Char::lowercaseChar)}" },
                ui.classroom.at.takeIf { it > 0 }?.let { "Classroom: ${syncText(it, now).replaceFirstChar(Char::lowercaseChar)}" },
            )
            if (updated.isNotEmpty()) item(key = "synced") {
                Column(Modifier.padding(horizontal = Edge, vertical = 12.dp)) { for (line in updated) Muted(line, small = true) }
            }
        }
    }
}

@Composable
private fun ListRow(
    d: Deadline,
    ui: UiState,
    model: LumusModel,
    now: Long,
    today: LocalDate,
    month: String?,
    showDate: Boolean,
    showCourse: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val date = dayOf(d.due)
    val done = d.status == DeadlineStatus.SUBMITTED
    val accent = if (date == today) colors.primary else colors.onSurface
    val classroom = LocalClassroom.current
    val details = joinDetails(
        d.course.takeIf { showCourse }.orEmpty(),
        statusNote(d, classroom),
        nightNote(d.due),
    )
    GutterRow(
        modifier,
        gutter = {
            if (showDate) Column(Modifier.padding(top = 10.dp).semantics(mergeDescendants = true) {}) {
                Text(date.dayOfMonth.toString(), style = MaterialTheme.typography.headlineMedium, color = accent, maxLines = 1, softWrap = false)
                Text(shortWeekday(date), style = MaterialTheme.typography.bodySmall, color = if (date == today) accent else colors.onSurfaceVariant)
                month?.let { Muted(it, small = true) }
            }
        },
    ) {
        val timeColor = when {
            done -> colors.onSurfaceVariant
            d.due <= now -> colors.error
            date == today -> lumus.deadline
            else -> colors.onSurface
        }
        val line = if (done || d.due > now) leadText(clockText(d.due), timeColor, details) else buildAnnotatedString {
            withStyle(SpanStyle(color = colors.error, fontWeight = FontWeight.SemiBold)) { append("${clockText(d.due)}  Đã quá hạn") }
            if (details.isNotEmpty()) append(", $details")
        }
        WorkRow(
            d.title,
            line,
            { openDeadline(model, d) },
            faded = done,
            tick = {
                if (!done) TaskTick(d, model)
                else if (ui.canUndoMark(d) || d.site == PERSONAL) {
                    CompletionTick("Hoàn tác ${d.title}", done = true) {
                        if (d.site == PERSONAL) model.setDone(d.id, false) else model.markComplete(d.completionKey(), false)
                    }
                }
            },
        )
    }
}
