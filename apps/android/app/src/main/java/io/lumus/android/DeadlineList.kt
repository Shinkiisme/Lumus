package io.lumus.android

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.draw.clip
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.items
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.draw.alpha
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

/** The weekday as a date column writes it: "Thứ 2", "CN". */
fun shortWeekday(date: LocalDate): String = if (date.dayOfWeek.value == 7) "CN" else "Thứ ${date.dayOfWeek.value + 1}"

/** The first date of another month than the one before it says which. */
fun monthNote(date: LocalDate, before: LocalDate): String? =
    if (date.year == before.year && date.month == before.month) null else "thg ${date.monthValue}"

@OptIn(ExperimentalMaterial3Api::class, androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
fun DeadlinesTab(
    ui: UiState,
    modifier: Modifier,
    model: LumusModel,
    list: LazyListState,
    header: @Composable (@Composable () -> Unit) -> Unit,
) {
    val now = now()
    val today = dayOf(now)
    val app = LocalContext.current.applicationContext as LumusApp
    var filtering by rememberSaveable { mutableStateOf(false) }
    var grouped by remember { mutableStateOf(app.deadlineGrouped) }
    var status by remember { mutableStateOf(app.deadlineStatus) }
    // A new filter starts at the top, where its chip is.
    fun group(on: Boolean) { grouped = on; if (!ui.sample) app.deadlineGrouped = on; list.requestScrollToItem(0) }
    fun pick(filter: StatusFilter?) { status = filter; if (!ui.sample) app.deadlineStatus = filter; list.requestScrollToItem(0) }
    val query = searchKey(ui.query.orEmpty())
    val palette = rememberPalette(ui)
    val found = remember(ui.agenda, ui.personal, ui.completed, now, query) {
        allDeadlines(ui, now).filter { query.isEmpty() || query in searchKey("${it.title} ${it.course}") }
    }
    val plain = status == null && !grouped && query.isEmpty()
    val rows = remember(found, status) {
        if (status == null) found.filterNot { it.status == DeadlineStatus.SUBMITTED } else filterByStatus(found, status)
    }
    // Overdue work stands apart; a filter for finished work has no such thing.
    val late = if (plain) rows.filter { it.due <= now && it.status != DeadlineStatus.SUBMITTED }.sortedBy { it.due } else emptyList()
    val nearest = if (plain) nearestOpen(rows, now) else null
    val rest = rows - late.toSet() - listOfNotNull(nearest).toSet()
    val sections = remember(rest, status, now) { sections(rest, now, includeDoneToday = status == StatusFilter.SUBMITTED) }
    val courses = remember(sections, grouped) { if (grouped) byCourse(sections.flatMap { it.items }) else emptyMap() }
    val upcoming = remember(found, now) {
        found.filter { it.status != DeadlineStatus.SUBMITTED || it.due > now || studyDay(it.due) == studyDay(now) }
    }
    val personal = upcoming.any { it.site == PERSONAL }
    val empty = sections.isEmpty() && late.isEmpty() && nearest == null

    if (filtering) ChoiceSheet("Lọc", { filtering = false }) {
        item("all") { ChoiceRow("Tất cả bài chưa xong", status == null) { pick(null) } }
        for ((f, n) in statusCounts(upcoming, status)) {
            item(f.name) { ChoiceRow(f.label(personal), status == f, count = "$n") { pick(f) } }
        }
        item("group") {
            Hairline(Modifier.padding(vertical = 8.dp))
            Row(
                Modifier.fillMaxWidth().clip(MaterialTheme.shapes.medium).toggleable(grouped, role = Role.Switch) { group(it) }
                    .heightIn(min = 56.dp).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(BY_COURSE, Modifier.weight(1f))
                Switch(grouped, null)
            }
        }
    }

    @Composable
    fun Line(d: Deadline, time: String, modifier: Modifier) =
        DueLine(d, ui, model, palette, now, modifier, time, course = !grouped)

    PullToRefreshBox(isRefreshing = ui.loading || ui.classroomBusy, onRefresh = { model.refresh() }, modifier = modifier) {
        LazyColumn(Modifier.fillMaxSize().page(), list, PaddingValues(bottom = AskRoom)) {
            item(key = "header") {
                header { HeaderAction("filter", "Lọc", dot = status != null || grouped) { filtering = true } }
            }
            ui.correction?.let { item("correction") { AfterCorrection(it, model) } }
            val chips = filterChips(status, grouped, personal)
            if (chips.isNotEmpty()) item(key = "chips") {
                FlowRow(Modifier.fillMaxWidth().padding(horizontal = Edge - 8.dp)) {
                    for (chip in chips) Row(
                        Modifier.clip(CircleShape).clickable(onClickLabel = "Bỏ lọc") { if (chip == BY_COURSE) group(false) else pick(null) }
                            .heightIn(min = 48.dp).padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(chip, style = MaterialTheme.typography.bodyMedium, color = lumus.blue)
                        Icon(icon("close"), "Bỏ lọc", Modifier.size(14.dp), tint = lumus.blue)
                    }
                }
            }
            item(key = "head-space") {
                val perch = nearest != null && late.isEmpty() && LocalDom.current != null
                Spacer(Modifier.height(if (perch) 38.dp else 20.dp))
            }

            if (pendingSignInSites(ui.sites).isNotEmpty() && !empty) item(key = "sign-in") {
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

            if (empty && !ui.loading) item(key = "empty") {
                val filtered = query.isNotEmpty() || status != null
                val noSource = !ui.hasDeadlineSource && !filtered && ui.sites.any { it.enabled }
                Column(Modifier.padding(horizontal = Edge)) {
                    Text(
                        if (noSource) NO_DATA else deadlinesEmptyText(ui.sites, filtered),
                        style = MaterialTheme.typography.bodyLarge,
                    )
                    if (!filtered) SignInLines(ui, model) { null }
                }
            }

            if (late.isNotEmpty()) {
                item(key = "late") { SectionLine("Quá hạn", lumus.warn) }
                items(late, key = { "${it.site}-${it.id}" }) { d -> Line(d, lateText(d.due, now), Modifier.animateItem()) }
                item(key = "late-space") { Spacer(Modifier.height(if (nearest != null && LocalDom.current != null) 30.dp else 14.dp)) }
            }
            nearest?.let { d ->
                item(key = "nearest") { NearestTask(d, ui, model, palette, now, today) }
            }

            if (grouped) {
                for ((key, group) in courses) {
                    item(key = "course-${key.first}-${key.second}") {
                        SectionLine(if (key.first == PERSONAL) key.second else "${key.second} (${key.first.uppercase()})")
                    }
                    items(group, key = { "${it.site}-${it.id}" }) { d ->
                        Line(d, "${dayOf(d.due).dayOfMonth}/${dayOf(d.due).monthValue} ${clockText(d.due)}", Modifier.animateItem())
                    }
                }
            } else for (section in sections) {
                item(key = "day-${section.date}") {
                    Column(Modifier.padding(top = if (section === sections.first()) 0.dp else 12.dp)) {
                        SectionLine(if (section.date < today || section.title !in listOf("Hôm nay", "Ngày mai")) longDay(section.date) else section.title)
                    }
                }
                items(section.items, key = { "${it.site}-${it.id}" }) { d -> Line(d, clockText(d.due), Modifier.animateItem()) }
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

/** The assignment due next, as a course block with its circle, under the time left. */
@Composable
private fun NearestTask(d: Deadline, ui: UiState, model: LumusModel, palette: Map<String, Int>, now: Long, today: LocalDate) {
    val marker = taskMarker(d.due, now)
    val course = d.course.takeIf { it.isNotBlank() }?.let { subjectIndex(palette, it) }
    val details = taskDetails(d, LocalClassroom.current, course = true)
    val date = dayOf(d.due)
    Column(Modifier.padding(horizontal = Edge).padding(bottom = 20.dp)) {
        TimeMarker(marker.text, marker.progress)
        Spacer(Modifier.height(10.dp))
        CourseBlock(course, BlockKind.Next, 16.dp, Hatch(0.47f, 0.74f), Modifier.fillMaxWidth(), { openDeadline(model, d) }) {
            Row(
                Modifier.heightIn(min = 162.dp).padding(start = 20.dp, end = 55.dp, top = 15.dp, bottom = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Box(Modifier.padding(top = 1.dp)) { TaskTick(d, palette, model) }
                Column(Modifier.weight(1f).heightIn(min = 135.dp), verticalArrangement = Arrangement.SpaceBetween) {
                    Column {
                        Text(wide(d.title, -0.024f), style = lumusStyle(20f, 1.24f, -0.024f, FontWeight.SemiBold), maxLines = 3, overflow = TextOverflow.Ellipsis)
                        if (details.isNotEmpty()) Text(details, Modifier.padding(top = 2.dp).alpha(0.86f), style = lumusStyle(15f, 1.45f, -0.008f))
                    }
                    // Another day than today says which.
                    Column(Modifier.padding(top = 8.dp)) {
                        if (date != today) Text(dayWords(date, today).replaceFirstChar(Char::uppercaseChar), Modifier.alpha(0.86f), style = lumusStyle(14f, 1.45f, -0.006f))
                        Text(clockText(d.due), style = lumusStyle(30f, 1.2f, -0.035f, FontWeight.SemiBold))
                    }
                }
            }
        }
    }
}

/** The second line of a task: its course, then what is worth saying about it. */
internal fun taskDetails(d: Deadline, classroom: ClassroomData?, course: Boolean): String = joinDetails(
    if (course) d.course else "",
    if (d.site == PERSONAL) "Việc cá nhân".takeIf { d.course.isBlank() } else statusNote(d, classroom),
    nightNote(d.due),
)

/** One task in a list, on Hôm nay and Deadline alike. */
@Composable
internal fun DueLine(
    d: Deadline,
    ui: UiState,
    model: LumusModel,
    palette: Map<String, Int>,
    now: Long,
    modifier: Modifier,
    time: String,
    course: Boolean = true,
) {
    val done = d.status == DeadlineStatus.SUBMITTED
    WorkLine(
        d.title, taskDetails(d, LocalClassroom.current, course), time, modifier,
        late = !done && d.due <= now, faded = done, onClick = { openDeadline(model, d) },
    ) {
        if (!done) TaskTick(d, palette, model)
        else {
            val undo: (() -> Unit)? = if (ui.canUndoMark(d) || d.site == PERSONAL) {
                { if (d.site == PERSONAL) model.setDone(d.id, false) else model.markComplete(d.completionKey(), false) }
            } else null
            TickCircle(if (undo == null) "Đã nộp: ${d.title}" else "Hoàn tác ${d.title}", null, done = true, key = d.snackKey(), onToggle = undo)
        }
    }
}
