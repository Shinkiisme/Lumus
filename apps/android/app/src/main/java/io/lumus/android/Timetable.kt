package io.lumus.android

import androidx.compose.ui.draw.clip
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.background
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import android.annotation.SuppressLint
import android.view.View
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.ui.platform.LocalView
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import kotlinx.coroutines.delay
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.time.LocalDate
import androidx.compose.material3.TextButton
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.ExamRow
import uniffi.lumus_core.LessonInfo
import uniffi.lumus_core.portalScript

private const val PORTAL = "https://new-portal4.hcmus.edu.vn"

/** Same rule as the desktop's lumus-portal: the school's https pages and Google's reCAPTCHA frame, nothing else. */
fun allowedPortalUrl(raw: String): Boolean {
    if (raw == "about:blank") return true
    val url = runCatching { java.net.URI(raw) }.getOrNull() ?: return false
    val host = url.host?.lowercase() ?: return false
    return url.scheme == "https" && url.rawUserInfo == null &&
        (host == "hcmus.edu.vn" || host.endsWith(".hcmus.edu.vn") ||
            (host in setOf("www.google.com", "www.recaptcha.net") && (url.rawPath ?: "").startsWith("/recaptcha/")))
}
// Two schedules of a term are a few dozen rows; anything far larger is not from the Portal page.
private const val LIMIT = 2 shl 20

/** "14 – 20 tháng 12", or "28/12 – 3/1" across months, as the desktop's planner titles a week. */
fun weekTitle(monday: LocalDate): String {
    val end = monday.plusDays(6)
    return if (monday.month == end.month) {
        "${monday.dayOfMonth} – ${end.dayOfMonth} tháng ${end.monthValue}"
    } else {
        "${monday.dayOfMonth}/${monday.monthValue} – ${end.dayOfMonth}/${end.monthValue}"
    }
}

// Portal can return parallel sections with identical names and start times.
// Number only duplicate identities, so inserting another event doesn't move row state.
private fun uniqueKeys(keys: List<String>): List<String> {
    val seen = mutableMapOf<String, Int>()
    return keys.map { key ->
        val occurrence = seen.getOrDefault(key, 0)
        seen[key] = occurrence + 1
        "$occurrence-$key"
    }
}

internal fun lessonKeys(lessons: List<LessonInfo>) =
    uniqueKeys(lessons.map { "${it.start}-${it.end}-${it.name}-${it.details}" })

@Composable
fun WeekScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val selected = ui.selectedDay ?: return
    val now = now()
    val today = LocalDate.now()
    val days = remember(selected, ui.month) { visibleDays(selected, ui.month) }
    val palette = rememberPalette(ui)
    var showOff by remember { mutableStateOf(false) }
    val events = remember(ui.week, ui.agenda, ui.personal, ui.completed, ui.exams, ui.google, today, showOff) { calendarEvents(ui, showOff) }
    val offCount = remember(ui.week, days) {
        val shown = days.mapTo(HashSet()) { it.toString() }
        ui.week.filter { it.date in shown }.sumOf { d -> d.lessons.count { it.off } }
    }
    val rows = events[selected].orEmpty()
    val keys = remember(rows) {
        uniqueKeys(rows.map { "${it.kind}-${it.key}-${it.at}-${it.lesson?.details.orEmpty()}" })
    }
    val context = androidx.compose.ui.platform.LocalContext.current
    var editing by remember(selected) { mutableStateOf<String?>(null) }
    var editingGoogle by remember { mutableStateOf<GoogleEvent?>(null) }
    var addingDay by remember { mutableStateOf<LocalDate?>(null) }
    var openDay by remember { mutableStateOf<LocalDate?>(null) }
    var sheetEditingExam by remember(openDay) { mutableStateOf<String?>(null) }
    addingDay?.let { targetDay -> GoogleEditor(model, targetDay, null) { addingDay = null } }
    editingGoogle?.let { ev ->
        val editDay = runCatching { LocalDate.parse(ev.start.take(10)) }.getOrDefault(openDay ?: selected)
        GoogleEditor(model, editDay, ev) { editingGoogle = null }
    }
    fun shift(n: Long) = model.showCalendar(if (ui.month) selected.plusMonths(n) else selected.plusWeeks(n))
    val listState = rememberLazyListState()
    var detail by remember(days) { mutableStateOf<CalendarItem?>(null) }
    val canAdd = ui.google.target.isNotEmpty() && selected >= today.minusDays(1) && selected <= today.plusDays(35)
    var reveal by remember { mutableStateOf<CalendarItem?>(null) }
    detail?.let { event ->
        // A class tapped in the month's day list has nowhere further to go.
        val action = if (event.exam != null) "Đổi ca thi" else if (ui.month) null else "Xem lịch ngày"
        BlockSheet(event, { detail = null }, action, { model.openEdit(it) }, { model.go(Screen.Assistant(ask = true, about = it)) }) {
            detail = null
            val targetDay = dayOf(event.at)
            model.showCalendar(targetDay)
            if (ui.month) {
                reveal = event
            } else {
                openDay = targetDay
                sheetEditingExam = event.exam?.key
            }
        }
    }
    openDay?.let { sheetDay ->
        val sheetRows = events[sheetDay].orEmpty()
        val sheetKeys = remember(sheetRows) {
            uniqueKeys(sheetRows.map { "${it.kind}-${it.key}-${it.at}-${it.lesson?.details.orEmpty()}" })
        }
        val canAddForSheet = ui.google.target.isNotEmpty() && sheetDay >= today.minusDays(1) && sheetDay <= today.plusDays(35)
        DaySheet(sheetDay, canAddForSheet, if (sheetRows.isEmpty()) emptyCalendarText(ui) else null, { addingDay = sheetDay }, { openDay = null }) {
            dayAgendaItems(sheetRows, sheetKeys, sheetDay, now, palette, ui, sheetEditingExam,
                { key -> sheetEditingExam = if (sheetEditingExam == key) null else key },
                { openDay = null; detail = it }, model)
        }
    }
    LaunchedEffect(reveal, selected) {
        val event = reveal ?: return@LaunchedEffect
        if (dayOf(event.at) != selected) return@LaunchedEffect
        editing = event.exam?.key
        // The controls, grid and day header precede the optional add button and agenda.
        val examIndex = rows.indexOf(event)
        val target = if (editing != null && examIndex >= 0) 4 + (if (canAdd) 1 else 0) + examIndex else 3
        listState.animateScrollToItem(target)
        reveal = null
    }
    val reduced = LocalReducedMotion.current
    val unit = if (ui.month) "Tháng" else "Tuần"
    val title = "Tháng ${selected.monthValue}" + if (selected.year != today.year) ", ${selected.year}" else ""
    @Composable fun rangeSwitch() {
        CappedFontScale(1.3f) {
            Row(Modifier.padding(end = 10.dp).background(lumus.soft, CircleShape).padding(4.dp)) {
                listOf("Tuần", "Tháng").forEachIndexed { index, name ->
                    val active = (index == 1) == ui.month
                    Box(Modifier.clip(CircleShape).then(if (active) Modifier.background(lumus.nang, CircleShape) else Modifier)
                        .selectable(active) { model.showCalendar(selected, index == 1) }
                        .heightIn(min = 32.dp).padding(horizontal = 15.dp), contentAlignment = Alignment.Center) {
                        Text(name, style = lumusStyle(14.5f, 1.4f, -.012f, if (active) FontWeight.SemiBold else FontWeight.Medium))
                    }
                }
            }
        }
    }
    @Composable fun offSwitch() {
        if (offCount > 0) TextButton({ showOff = !showOff }) { Text("${if (showOff) "Ẩn" else "Hiện"} $offCount buổi nghỉ", maxLines = 1) }
    }
    Column(modifier.page()) {
        FadingList(Modifier.weight(1f).fillMaxWidth(), state = listState, contentPadding = PaddingValues(bottom = AskRoom)) {
            item("controls") {
                if (ui.screen == Screen.Home) {
                    ScreenHeader(title)
                    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Edge, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        rangeSwitch()
                        Spacer(Modifier.weight(1f))
                        offSwitch()
                    }
                    Spacer(Modifier.height(14.dp))
                } else Box(Modifier.padding(start = 10.dp)) { offSwitch() }
                if (ui.portal?.ctda == true) Box(Modifier.flatInset()) { GroupRow(
                    "Thời khoá biểu CTĐA của khoa CNTT",
                    if (ui.pdfLoading) "Đang tải…" else "Mở TKB (PDF)",
                    onClick = { model.timetableDocument { openFile(context, it, model::notify) } },
                    chevron = true,
                ) }
            }
            item("calendar") {
                AnimatedContent(
                    modifier = Modifier.pointerInput(selected, ui.month) {
                        var dx = 0f
                        detectHorizontalDragGestures(onDragStart = { dx = 0f }, onDragEnd = {
                            if (kotlin.math.abs(dx) > 48.dp.toPx()) shift(if (dx < 0) 1 else -1)
                        }) { _, delta -> dx += delta }
                    },
                    targetState = Triple(ui.month, days.first(), days),
                    contentKey = { it.first to it.second },
                    transitionSpec = {
                        directionalSlideTransition(dateDirection(initialState.second, targetState.second), reduced, 0.08f, Motion.MediumMs)
                    },
                    label = "calendarRange",
                ) { (isMonth, _, shown) ->
                    if (isMonth) {
                        CalendarGrid(shown, selected, events) { model.showCalendar(it) }
                    } else {
                        WeekTimetableGrid(
                            days = shown,
                            selected = selected,
                            events = events,
                            palette = palette,
                            now = now,
                            twoCampuses = ui.twoCampuses,
                            choose = { date -> if (date == selected) openDay = date else model.showCalendar(date) },
                            more = { openDay = selected },
                            open = { detail = it },
                        )
                    }
                }
            }
            item("navigation") {
                Row(Modifier.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    IconButton({ shift(-1) }) { Icon(icon("left"), "$unit trước") }
                    Text(if (ui.month) title else weekTitle(days.first()), Modifier.weight(1f), textAlign = TextAlign.Center)
                    if (today != selected) TextButton({ model.showCalendar(today) }) { Text("Hôm nay") }
                    IconButton({ shift(1) }) { Icon(icon("right"), "$unit sau") }
                }
            }
            if (ui.month || rows.none { it.lesson != null || it.exam != null }) {
                item("day") {
                    FlatHeading(day(selected))
                }
                if (canAdd) item("add") {
                    LButton("Thêm sự kiện", { addingDay = selected }, Modifier.padding(horizontal = Edge), kind = Kind.Tint, leading = icon("plus"))
                }
                if (rows.isEmpty()) item("empty") { Muted(emptyCalendarText(ui), Modifier.padding(horizontal = Edge, vertical = 12.dp)) }
                dayAgendaItems(rows, keys, selected, now, palette, ui, editing, { key -> editing = if (editing == key) null else key }, { detail = it }, model)
            }
            else {
                val work = rows.filter { it.lesson == null && it.exam == null }
                dayAgendaItems(work, uniqueKeys(work.map { it.key }), selected, now, palette, ui, null, {}, {}, model)
                item("all") { TextButton({ openDay = selected }, Modifier.padding(start = 10.dp)) { Text("Xem lịch ngày") } }
            }
            item("exams") { UpcomingExams(ui, now, model) }
        }
    }
}

private fun emptyCalendarText(ui: UiState): String =
    if (!ui.hasDeadlineSource && !ui.hasTimetable) "Chưa có dữ liệu cho ngày này." else "Ngày này không có sự kiện."

/** The next few exams still to come. */
internal fun upcomingExams(rows: List<ExamRow>, now: Long, limit: Int = 3): List<ExamRow> =
    rows.filter { (it.at ?: 0) > now }.sortedBy { it.at }.take(limit)

@Composable
private fun UpcomingExams(ui: UiState, now: Long, model: LumusModel) {
    val next = remember(ui.exams, now) { upcomingExams(ui.exams?.rows.orEmpty(), now) }
    val palette = rememberPalette(ui)
    Column {
        Hairline(Modifier.padding(horizontal = Edge).padding(top = 12.dp))
        FlatHeading("Ca thi sắp tới")
        if (next.isEmpty()) {
            Muted(
                when {
                    ui.exams == null && ui.examsLoading -> "Đang tải lịch thi…"
                    ui.exams == null -> "Chưa có dữ liệu ca thi."
                    else -> "Chưa có ca thi nào sắp tới."
                },
                Modifier.padding(horizontal = Edge, vertical = 4.dp),
            )
        }
        for (e in next) ExamEntry(e, "${shortDate(dayOf(e.at!!))}, ${clockText(e.at!!)}", palette, ui.twoCampuses) { model.openExams() }
        TextButton({ model.openExams() }, Modifier.padding(start = 8.dp)) { Text("Xem tất cả ca thi") }
        if (!ui.hasDeadlineSource && !ui.hasTimetable) Column(Modifier.padding(horizontal = Edge)) { SignInLines(ui, model) { null } }
    }
}

/** The chosen day, drawn as on Hôm nay. */
private fun LazyListScope.dayAgendaItems(
    rows: List<CalendarItem>,
    keys: List<String>,
    date: LocalDate,
    now: Long,
    palette: Map<String, Int>,
    ui: UiState,
    editingExam: String?,
    onToggleExam: (String) -> Unit,
    openLesson: (CalendarItem) -> Unit,
    model: LumusModel,
) {
    val lessons = rows.mapNotNull { it.lesson }
    itemsIndexed(rows, key = { i, _ -> keys[i] }) { i, event ->
        event.google?.let { ev -> EventRow(ev, if (ev.start.length == 10) "Cả ngày" else ev.start.substring(11, 16), model) }
        event.lesson?.let { LessonEntry(it, now, ui.twoCampuses, lessons, palette) { openLesson(event) } }
        event.deadline?.let { d ->
            if (d.status == DeadlineStatus.SUBMITTED) {
                Box(Modifier.padding(horizontal = 8.dp)) { CompletedTask(d, ui.canUndoMark(d), model) }
            } else {
                DueEntry(d, ui, model, now, date == LocalDate.now())
            }
        }
        event.exam?.let { exam ->
            val reduced = LocalReducedMotion.current
            ExamEntry(exam, clockText(event.at), palette, ui.twoCampuses) { onToggleExam(exam.key) }
            AnimatedVisibility(
                visible = editingExam == exam.key,
                enter = expandSectionEnter(reduced),
                exit = shrinkSectionExit(reduced),
            ) {
                Column(Modifier.padding(horizontal = Edge)) { ExamEditor(exam, model) { onToggleExam(exam.key) } }
            }
        }
    }
}

@Composable
private fun DaySheet(
    sheetDay: LocalDate,
    canAdd: Boolean,
    empty: String?,
    onAdd: () -> Unit,
    dismiss: () -> Unit,
    agenda: LazyListScope.() -> Unit,
) {
    ChoiceSheet(day(sheetDay), dismiss) {
        if (canAdd) item("add") {
            LButton("Thêm sự kiện", onAdd, Modifier.fillMaxWidth().padding(horizontal = Edge).padding(bottom = 8.dp), kind = Kind.Tint, leading = icon("plus"))
        }
        if (empty != null) item("empty") { Muted(empty, Modifier.padding(horizontal = Edge, vertical = 24.dp)) }
        agenda()
        item("end") { Spacer(Modifier.height(16.dp)) }
    }
}

/** Everything known about one block of the grid. */
@Composable
private fun BlockSheet(event: CalendarItem, dismiss: () -> Unit, action: String?, edit: (String) -> Unit, ask: (About) -> Unit, open: () -> Unit) {
    val lesson = event.lesson
    val exam = event.exam
    val title = lesson?.name ?: exam?.name ?: return
    ChoiceSheet(title, dismiss) {
        item("details") {
            Column(
                Modifier.padding(vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val end = lesson?.end ?: (event.at + 3600)
                Text("${day(dayOf(event.at))}, ${clockText(event.at)} đến ${clockText(end)}")
                if (exam != null) {
                    Text("Ca thi", color = lumus.ink, fontWeight = FontWeight.SemiBold)
                    Muted("Giờ kết thúc dự kiến", small = true)
                    if (examDetails(exam).isNotEmpty()) Text(examDetails(exam))
                    if (exam.mine) Text(MINE)
                } else if (lesson != null) {
                    if (lesson.off) Text("Nghỉ", fontWeight = FontWeight.SemiBold)
                    val lines = listOf(lessonRoom(lesson.room), lesson.kind, lesson.group, lesson.note)
                        .filter(String::isNotBlank)
                    for (line in lines) Text(line)
                    if (lesson.details.isNotBlank() && !lesson.mine) Muted(scheduleText(lesson.details, true))
                }
                LButton("Sửa", { dismiss(); edit(lesson?.id ?: "x:${exam?.key}") }, Modifier.fillMaxWidth(), kind = Kind.Tint)
                (lesson?.let(::aboutOf) ?: exam?.let(::aboutOf))?.let { about ->
                    LButton(if (lesson != null) "Nhắn Lumus về buổi này" else "Nhắn Lumus về ca thi này", { dismiss(); ask(about) },
                        Modifier.fillMaxWidth(), kind = Kind.Quiet)
                }
                if (action != null) LButton(action, open, Modifier.fillMaxWidth(), kind = Kind.Quiet)
            }
        }
    }
}

/**
 * The official Portal in a WebView. The student signs in there (CAPTCHA included); the desktop's page
 * script then reads the term's timetable and exams and posts them back.
 */
@OptIn(ExperimentalMaterial3Api::class)
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun PortalScreen(model: LumusModel, reading: Boolean) {
    LaunchedEffect(reading) {
        if (reading) {
            delay(90_000)
            model.portalMessage("""{"error":"network"}""")
        }
    }
    var done by remember { mutableStateOf(false) }
    val ctda = remember { model.ui.value.portal?.ctda == true }
    val origin = if (ctda) "https://portal.ctdb.hcmus.edu.vn" else PORTAL
    val start = if (ctda) "$origin/Login?returnurl=%2f" else "$origin/"
    val script by androidx.compose.runtime.produceState<String?>(null) {
        value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { portalScript() }
    }
    val supported = remember { WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER) }
    // Keep the same WebView mounted while Portal fetches the tables.
    Scaffold(
        modifier = if (reading) Modifier.size(0.dp) else Modifier.fillMaxSize(),
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
                title = { Text(if (ctda) "Portal CTĐA khoa CNTT" else "Portal HCMUS") },
                navigationIcon = { IconButton(onClick = model::closePortal) { Icon(icon("close"), "Huỷ đăng nhập") } },
            )
        },
    ) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            if (!supported) {
                Text(
                    "WebView trên máy đã cũ, chưa đọc được Portal. Cập nhật Android System WebView rồi thử lại.",
                    Modifier.padding(16.dp),
                )
                return@Box
            }
            val pageScript = script
            if (pageScript == null) {
                Text("Đang chuẩn bị lịch học…", Modifier.align(Alignment.Center))
                return@Box
            }
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { context ->
                    WebView(context).apply {
                        settings.javaScriptEnabled = true
                        settings.domStorageEnabled = true
                        settings.allowFileAccess = false
                        settings.allowContentAccess = false
                        // Leave room for the login form and CAPTCHA on narrow screens.
                        settings.useWideViewPort = true
                        val metrics = resources.displayMetrics
                        setInitialScale((100 * minOf(metrics.density, metrics.widthPixels / 440f)).toInt())
                        settings.builtInZoomControls = true
                        settings.displayZoomControls = false
                        // Only the Portal's own top page can post to Lumus.
                        WebViewCompat.addWebMessageListener(this, "ipc", setOf(origin)) { _, message, _, mainFrame, _ ->
                            val body = message.data
                            if (!mainFrame || done || body == null) return@addWebMessageListener
                            if (body == "show" && model.ui.value.portalPhase == PortalPhase.Reading) {
                                loadUrl(start)
                            }
                            done = body != "hide" && body != "show"
                            model.portalMessage(if (body.length <= LIMIT) body else """{"error":"size"}""")
                        }
                        webViewClient = object : WebViewClient() {
                            override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean =
                                !allowedPortalUrl(req.url.toString())

                            override fun onPageFinished(view: WebView, url: String) {
                                if (!done && url.startsWith("$origin/")) {
                                    if (url.substringBefore('?').endsWith("/login.aspx", ignoreCase = true)) {
                                        model.portalMessage("show")
                                    }
                                    view.evaluateJavascript(
                                        "document.querySelector('input[type=password]')?.scrollIntoView({block:'nearest',inline:'center'})",
                                        null,
                                    )
                                    view.evaluateJavascript(pageScript, null)
                                }
                            }
                        }
                        loadUrl(start)
                    }
                },
                update = { view ->
                    if (reading) view.clearFocus()
                    view.visibility = if (reading) View.INVISIBLE else View.VISIBLE
                },
                onRelease = { view ->
                    done = true
                    view.stopLoading()
                    view.destroy()
                },
            )
        }
    }
}

/** The Lịch tab: the calendar and the next exams. */
@Composable
fun CalendarTab(ui: UiState, modifier: Modifier, model: LumusModel) = WeekScreen(ui, modifier, model)
