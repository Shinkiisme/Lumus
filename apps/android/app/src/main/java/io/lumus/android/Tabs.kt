package io.lumus.android

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.launch
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.NewsPost
import uniffi.lumus_core.examMask

private fun now() = System.currentTimeMillis() / 1000

/** Moodle deadlines and personal tasks, as the desktop lists them together. */
fun allDeadlines(ui: UiState, now: Long): List<Deadline> {
    val personal = ui.personal.mapNotNull(::asDeadline)
        // Finished tasks drop off once their day is over, like the desktop's list.
        .filter { it.due > now || (it.status != DeadlineStatus.SUBMITTED && studyDay(it.due) == studyDay(now)) }
    return ui.agenda?.items.orEmpty() + personal
}

@Composable
fun Muted(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

@Composable
fun SectionTitle(text: String) =
    Text(text, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 12.dp, bottom = 2.dp))

@Composable
private fun Notice(text: String, action: String? = null, onAction: () -> Unit = {}) {
    Card(Modifier.fillMaxWidth(), colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer)) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(text)
            if (action != null) OutlinedButton(onClick = onAction) { Text(action) }
        }
    }
}

private fun LazyListScope.signIn(ui: UiState, model: LumusModel) {
    items(ui.sites.filter { !it.signedIn }, key = { "site-" + it.key }) { site ->
        Card(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(16.dp)) {
                Text("Courses ${site.name}", fontWeight = FontWeight.SemiBold)
                Text("Chưa đăng nhập. Đăng nhập để Lumus đọc hạn nộp và nhắc bạn.")
                Spacer(Modifier.height(8.dp))
                Button(onClick = { model.startLogin(site) }) { Text("Đăng nhập") }
            }
        }
    }
}

fun openDeadline(model: LumusModel, d: Deadline) {
    if (d.site == PERSONAL) model.editTask(d.id) else model.go(Screen.Detail(d))
}

@Composable
fun DeadlineRow(d: Deadline, model: LumusModel) {
    Card(Modifier.fillMaxWidth().clickable { openDeadline(model, d) }) {
        Row(Modifier.padding(start = 4.dp, end = 16.dp, top = 12.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            if (d.site == PERSONAL) {
                Checkbox(checked = d.status == DeadlineStatus.SUBMITTED, onCheckedChange = { model.setDone(d.id, it) })
            } else {
                Spacer(Modifier.width(12.dp))
            }
            Column(Modifier.weight(1f)) {
                Text(d.title, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                if (d.course.isNotEmpty()) {
                    Text(d.course, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(dueText(d.due), style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                    StatusLabel(d)
                }
            }
        }
    }
}

@Composable
fun StatusLabel(d: Deadline) {
    val color = when (d.status) {
        DeadlineStatus.SUBMITTED -> MaterialTheme.colorScheme.primary
        DeadlineStatus.UNKNOWN -> MaterialTheme.colorScheme.error
        else -> MaterialTheme.colorScheme.onSurfaceVariant
    }
    val text = when {
        d.site == PERSONAL -> if (d.status == DeadlineStatus.SUBMITTED) "Đã xong" else "Việc cá nhân"
        d.quiz -> "Bài kiểm tra · " + statusText(d.status)
        else -> statusText(d.status)
    }
    Text(text, style = MaterialTheme.typography.labelMedium, color = color)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TodayTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val now = now()
    val today = studyDay(now)
    val tomorrow = today.plusDays(1)
    val open = allDeadlines(ui, now).filter { it.status != DeadlineStatus.SUBMITTED }.sortedBy { it.due }
    val dueToday = open.filter { studyDay(it.due) == today }
    val dueTomorrow = open.filter { studyDay(it.due) == tomorrow }
    val exams = ui.exams?.rows.orEmpty().filter { it.at != null }
    fun examsOn(d: LocalDate) = exams.filter { studyDay(it.at!!) == d || dayOf(it.at!!) == d }
    val examsToday = examsOn(today)
    val examsTomorrow = examsOn(tomorrow)
    val late = dueToday.count { it.due <= now }
    val drafts = dueToday.count { it.status == DeadlineStatus.DRAFT }
    val since = now - 86_400
    val recent = ui.notices.filter { it.at >= since }.take(3)
    val parts = buildList {
        add(if (dueToday.isEmpty()) "Hôm nay không còn việc nào" else "Hôm nay còn ${dueToday.size} việc")
        if (late > 0) add("$late đã quá hạn")
        if (drafts > 0) add("$drafts bản nháp")
        if (examsToday.isNotEmpty()) add("${examsToday.size} ca thi")
    }
    PullToRefreshBox(isRefreshing = ui.loading, onRefresh = { model.refresh(); model.loadExams(false) }, modifier = modifier) {
        LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            item(key = "title") {
                Column {
                    Text(longDay(today), style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                    Muted(parts.joinToString(", "))
                }
            }
            signIn(ui, model)
            if (examsToday.isNotEmpty()) {
                item(key = "exams-h") { SectionTitle("Thi hôm nay") }
                items(examsToday, key = { "et-" + it.key }) { ExamLine(it, now) { model.selectTab(Tab.EXAMS) } }
            }
            if (dueToday.isNotEmpty()) {
                item(key = "today-h") { SectionTitle("Cần xong hôm nay") }
                items(dueToday, key = { "t-" + it.site + it.id }) { DeadlineRow(it, model) }
            }
            if (recent.isNotEmpty()) {
                item(key = "notices-h") {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.weight(1f)) { SectionTitle("Thông báo gần đây") }
                        TextButton(onClick = { model.go(Screen.Notices) }) { Text("Xem tất cả") }
                    }
                }
                items(recent, key = { "n-" + it.at + it.body.hashCode() }) { n ->
                    Card(Modifier.fillMaxWidth().clickable { model.open(n.link) }) {
                        Column(Modifier.padding(16.dp)) {
                            Text(n.kind, fontWeight = FontWeight.SemiBold)
                            Text(n.body, maxLines = 3, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }
            if (dueTomorrow.isNotEmpty() || examsTomorrow.isNotEmpty()) {
                item(key = "tomorrow-h") { SectionTitle("Ngày mai") }
                items(examsTomorrow, key = { "em-" + it.key }) { ExamLine(it, now) { model.selectTab(Tab.EXAMS) } }
                items(dueTomorrow.take(3), key = { "m-" + it.site + it.id }) { DeadlineRow(it, model) }
                if (dueTomorrow.size > 3) item(key = "more") {
                    TextButton(onClick = { model.selectTab(Tab.DEADLINES) }) { Text("Xem thêm ${dueTomorrow.size - 3} việc") }
                }
            }
            item(key = "add") {
                OutlinedButton(onClick = { model.newTask() }, Modifier.padding(top = 8.dp)) { Text("Thêm việc") }
            }
        }
    }
}

private fun dayOf(at: Long): LocalDate = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault()).toLocalDate()

@Composable
private fun ExamLine(e: ExamRow, now: Long, onClick: () -> Unit) {
    Card(Modifier.fillMaxWidth().clickable(onClick = onClick)) {
        Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(e.name, fontWeight = FontWeight.SemiBold)
                Muted(examDetails(e))
            }
            Column(horizontalAlignment = Alignment.End) {
                Text(clockText(e.at!!), fontWeight = FontWeight.SemiBold)
                Muted(countdown(e.at!!, now))
            }
        }
    }
}

private fun examDetails(e: ExamRow): String =
    listOf(e.kind, e.`class`, e.place).filter { it.isNotEmpty() }.joinToString(", ")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DeadlinesTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val now = now()
    val list = remember(ui.agenda, ui.personal, now / 60) { sections(allDeadlines(ui, now), now) }
    PullToRefreshBox(isRefreshing = ui.loading, onRefresh = { model.refresh() }, modifier = modifier) {
        LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            signIn(ui, model)
            item(key = "head") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        ui.agenda?.let { a ->
                            Muted("Cập nhật lúc ${dueText(a.synced)}" + if (a.quizMissing) ". Có trang chưa trả về bài kiểm tra." else "")
                        }
                    }
                    TextButton(onClick = { model.newTask() }) { Text("Thêm việc") }
                }
            }
            if (list.isEmpty() && !ui.loading) {
                item(key = "empty") { Text("Không có hạn nộp nào sắp tới.", Modifier.padding(vertical = 24.dp)) }
            }
            for (section in list) {
                item(key = "h-" + section.title) { SectionTitle(section.title) }
                items(section.items, key = { it.site + "-" + it.id }) { DeadlineRow(it, model) }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExamsTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val book = ui.exams
    val now = now()
    var editing by rememberSaveable { mutableStateOf<String?>(null) }
    var showHidden by rememberSaveable { mutableStateOf(false) }
    PullToRefreshBox(isRefreshing = ui.examsLoading, onRefresh = { model.loadExams(true) }, modifier = modifier) {
        LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            item(key = "sync") {
                Muted(
                    when {
                        ui.examsLoading -> "Đang tải lịch thi…"
                        book == null || book.refreshed <= 0 -> "Chưa cập nhật"
                        else -> "Cập nhật lúc ${dueText(book.refreshed)}"
                    },
                )
            }
            if (book == null) return@LazyColumn
            book.status?.let { status ->
                item(key = "status") {
                    when {
                        book.login -> Notice(status, "Mở Cài đặt") { model.go(Screen.Settings) }
                        book.retry -> Notice(status, "Thử lại") { model.loadExams(true) }
                        else -> Notice(status)
                    }
                }
            }
            val scheduled = book.rows.filter { it.at != null }
            val waiting = book.rows.filter { it.at == null }
            if (book.rows.isEmpty() && book.hidden.isEmpty() && !ui.examsLoading && book.status == null) {
                item(key = "empty") { Text("Không có lịch thi sắp tới", Modifier.padding(vertical = 24.dp)) }
            }
            items(scheduled, key = { it.key }) { e ->
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Card(Modifier.fillMaxWidth().clickable { editing = if (editing == e.key) null else e.key }) {
                        Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.width(72.dp)) {
                                Text(clockText(e.at!!), fontWeight = FontWeight.Bold)
                                Muted(dayOf(e.at!!).let { "%02d/%02d".format(it.dayOfMonth, it.monthValue) })
                            }
                            Column(Modifier.weight(1f)) {
                                Text(e.name, fontWeight = FontWeight.SemiBold)
                                Muted(examDetails(e))
                            }
                            Text(countdown(e.at!!, now), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                        }
                    }
                    if (editing == e.key) ExamEditor(e, model) { editing = null }
                }
            }
            if (waiting.isNotEmpty()) {
                item(key = "waiting-h") {
                    Column {
                        SectionTitle("Chưa xếp ca")
                        Muted("Chọn ca thi, nhập giờ thi riêng, hoặc chọn Không thi nếu môn không có thi (xem lại ở mục Đã ẩn).")
                    }
                }
                items(waiting, key = { it.key }) { e ->
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(e.name, Modifier.weight(1f), fontWeight = FontWeight.SemiBold)
                            Muted(if (e.separate) "${e.kind}, thi riêng" else e.kind)
                        }
                        if (editing == e.key) {
                            ExamEditor(e, model) { editing = null }
                        } else {
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                if (e.options.isNotEmpty()) TextButton(onClick = { editing = e.key }) { Text("Chọn ca thi") }
                                if (e.separate) {
                                    TextButton(onClick = { editing = e.key }) { Text("Nhập giờ thi riêng") }
                                } else {
                                    TextButton(onClick = { model.chooseExam(e.key, "@"); editing = e.key }) { Text("Thi riêng") }
                                }
                                TextButton(onClick = { model.chooseExam(e.key, "!") }) {
                                    Text("Không thi", color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                            }
                        }
                    }
                }
            }
            if (book.hidden.isNotEmpty()) {
                item(key = "hidden-h") {
                    TextButton(onClick = { showHidden = !showHidden }) {
                        Text((if (showHidden) "▾ " else "▸ ") + "Đã ẩn (${book.hidden.size})")
                    }
                }
                if (showHidden) items(book.hidden, key = { "hid-" + it.key }) { e ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(e.name, Modifier.weight(1f))
                        Muted(e.kind)
                        TextButton(onClick = { model.restoreExam(e.key) }) { Text("Hiện lại") }
                    }
                }
            }
            item(key = "source") {
                TextButton(onClick = { openLink(context, book.source) }) { Text("Xem lịch thi gốc") }
            }
        }
    }
}

@Composable
private fun ExamEditor(e: ExamRow, model: LumusModel, onDone: () -> Unit) {
    val scope = rememberCoroutineScope()
    var typed by remember(e.key) { mutableStateOf(e.typed) }
    var invalid by remember(e.key) { mutableStateOf(false) }
    Card(Modifier.fillMaxWidth(), colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (o in e.options) {
                Card(
                    Modifier.fillMaxWidth().clickable { model.chooseExam(e.key, o.value); onDone() },
                    colors = CardDefaults.cardColors(
                        containerColor = if (o.first) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surface,
                    ),
                ) {
                    Column(Modifier.padding(12.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(dueText(o.at), fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
                            if (o.first) Text("Tự khớp ban đầu", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
                        }
                        Muted(o.details)
                    }
                }
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = { model.chooseExam(e.key, "@") }) { Text("Thi riêng") }
                TextButton(onClick = { model.chooseExam(e.key, "!"); onDone() }) {
                    Text(if (e.mid) "Không thi giữa kỳ" else "Không thi cuối kỳ", color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                if (e.chosen) TextButton(onClick = { model.resetExam(e.key); onDone() }) {
                    Text(if (e.automatic) "Về ca tự khớp" else "Bỏ lựa chọn")
                }
            }
            if (e.separate) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = typed,
                        onValueChange = { typed = examMask(typed, it); invalid = false },
                        placeholder = { Text("hh:mm dd/mm/yyyy") },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    Button(onClick = {
                        scope.launch { if (model.setExamTime(e.key, typed)) onDone() else invalid = true }
                    }) { Text("Lưu") }
                }
                if (invalid) Text("Nhập giờ và ngày hợp lệ, ví dụ 09:55 20/12/2026.", color = MaterialTheme.colorScheme.error)
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewsTab(ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val book = ui.news
    val posts = when (ui.newsFilter) {
        NewsFilter.SAVED -> book?.saved.orEmpty()
        NewsFilter.ALL -> book?.posts.orEmpty()
        NewsFilter.FOR_YOU -> book?.posts.orEmpty().filter { it.hidden == null }
    }.filter { ui.newsTopic == null || it.topic == ui.newsTopic }
    // The newest post meant for the student stands out, as on the desktop.
    val featured = posts.indexOfFirst { it.hidden == null }
    PullToRefreshBox(isRefreshing = ui.newsLoading && book != null, onRefresh = { model.loadNews(true) }, modifier = modifier) {
        LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            item(key = "search") {
                OutlinedTextField(
                    value = ui.newsQuery,
                    onValueChange = model::searchNews,
                    placeholder = { Text("Tìm tin trường") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            item(key = "filters") {
                Column {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (f in NewsFilter.entries) {
                            FilterChip(selected = ui.newsFilter == f, onClick = { model.filterNews(f) }, label = { Text(f.label) })
                        }
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(selected = ui.newsTopic == null, onClick = { model.topicNews(null) }, label = { Text("Mọi chủ đề") })
                        for (t in book?.topics.orEmpty()) {
                            FilterChip(selected = ui.newsTopic == t, onClick = { model.topicNews(t) }, label = { Text(t) })
                        }
                    }
                }
            }
            book?.error?.let { item(key = "error") { Notice(it, "Thử lại") { model.loadNews(true) } } }
            if (book == null || (ui.newsLoading && posts.isEmpty())) {
                item(key = "loading") { Muted("Đang tải tin trường…", Modifier.padding(vertical = 24.dp)) }
            } else if (posts.isEmpty()) {
                item(key = "empty") {
                    Text(
                        if (ui.newsFilter == NewsFilter.SAVED) "Chưa lưu tin nào." else "Không tìm thấy tin phù hợp",
                        Modifier.padding(vertical = 24.dp),
                    )
                }
            }
            items(posts.size, key = { "p-" + posts[it].link }) { i ->
                NewsRow(posts[i], i == featured, model) { openLink(context, posts[i].link) }
            }
            if (ui.newsFilter != NewsFilter.SAVED && book != null && !book.end) {
                item(key = "more") {
                    OutlinedButton(onClick = { model.moreNews() }, enabled = !ui.newsLoading) {
                        Text(if (ui.newsLoading) "Đang tải…" else "Xem tin cũ hơn")
                    }
                }
            }
        }
    }
}

@Composable
private fun NewsRow(post: NewsPost, featured: Boolean, model: LumusModel, onOpen: () -> Unit) {
    var menu by remember { mutableStateOf(false) }
    val date = dayOf(post.day)
    val accent = if (featured) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
    Card(Modifier.fillMaxWidth().clickable(onClick = onOpen)) {
        Row(Modifier.padding(start = 12.dp, top = 12.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.width(48.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text("%02d".format(date.dayOfMonth), style = MaterialTheme.typography.titleLarge, color = accent)
                Text(
                    if (date.year == LocalDate.now().year) "Thg ${date.monthValue}" else "%02d/%d".format(date.monthValue, date.year),
                    style = MaterialTheme.typography.labelSmall,
                    color = accent,
                )
            }
            Column(Modifier.weight(1f).padding(start = 12.dp)) {
                Text(
                    post.title,
                    fontWeight = if (featured) FontWeight.Bold else FontWeight.Normal,
                    color = if (post.hidden != null) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                )
                val why = post.hidden ?: post.reason
                Text(
                    post.topic + (why?.let { " ($it)" } ?: "") + if (post.saved) " · Đã lưu" else "",
                    style = MaterialTheme.typography.labelSmall,
                    color = accent,
                )
            }
            Box {
                TextButton(onClick = { menu = true }) { Text("⋮") }
                DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                    DropdownMenuItem(text = { Text("Nhắc tôi") }, onClick = { menu = false; model.remind(post.link) })
                    DropdownMenuItem(text = { Text(if (post.saved) "Bỏ lưu" else "Lưu tin") }, onClick = { menu = false; model.bookmark(post.link) })
                    DropdownMenuItem(
                        text = { Text(if (post.ignored) "Quan tâm lại" else "Không quan tâm") },
                        onClick = { menu = false; model.ignore(post.link) },
                    )
                }
            }
        }
    }
}
