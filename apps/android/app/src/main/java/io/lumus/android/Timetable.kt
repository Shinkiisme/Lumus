package io.lumus.android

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
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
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
internal fun TodayLessonCardRow(l: LessonInfo, now: Long, palette: Map<String, Int>, onDone: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val live = !l.off && now >= l.start && now < l.end
    val ink = if (l.off) colors.onSurfaceVariant else colors.onSurface
    val accent = if (l.off) lumus.tertiary else subjectAccent(palette, l.name, lumus.dark)
    val metadata = listOf(l.note, l.kind, l.group).filter { it.isNotBlank() }.joinToString(" · ")
        .ifEmpty { if (l.room.isEmpty()) l.details else "" }
    Row(
        Modifier.fillMaxWidth().padding(start = if (l.off) Gutter else 0.dp, end = Gutter, top = 12.dp, bottom = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(if (l.off) 10.dp else 0.dp),
    ) {
        if (!l.off) Box(Modifier.align(Alignment.CenterVertically)) {
            CompletionTick(false, "Đánh dấu đã kết thúc", onClick = onDone)
        }
        Column(Modifier.widthIn(min = 52.dp), horizontalAlignment = Alignment.End) {
            Text(clockText(l.start), fontWeight = FontWeight.SemiBold, color = if (live) colors.primary else ink)
            Muted(clockText(l.end), small = true)
        }
        Box(Modifier.padding(top = 8.dp).width(if (l.off) 8.dp else 28.dp), contentAlignment = Alignment.Center) {
            Box(Modifier.size(8.dp).background(accent, CircleShape))
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(
                l.name, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold, color = ink,
                textDecoration = if (l.off) TextDecoration.LineThrough else null,
                maxLines = 2, overflow = TextOverflow.Ellipsis,
            )
            if (metadata.isNotEmpty()) Muted(metadata, small = true)
            if (l.room.isNotEmpty() || live || l.off) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (l.room.isNotEmpty()) StatusPill(l.room, PillColors(lumus.well, lumus.ink))
                    if (live) StatusPill("Đang học", lumus.active)
                    if (l.off) StatusPill("Nghỉ", PillColors(lumus.well, lumus.secondary))
                }
            }
        }
    }
}

@Composable
fun LessonRow(l: LessonInfo, now: Long, first: Boolean, last: Boolean, palette: Map<String, Int> = emptyMap()) {
    val held = !l.off && now >= l.start && now < l.end
    TimelineRow(
        time = clockText(l.start), below = clockText(l.end),
        title = l.name, subtitle = l.details,
        remain = if (held) "Đang học" else if (l.off) "Nghỉ" else "",
        accent = if (l.off) lumus.tertiary else subjectAccent(palette, l.name, lumus.dark),
        pill = if (l.off) PillColors(lumus.well, lumus.secondary) else lumus.active,
        active = held, struck = l.off, faded = l.off || now >= l.end,
        first = first, last = last,
    )
}

/** Asks for the Portal while Lumus has no timetable yet. */
fun LazyListScope.portalPrompt(ui: UiState, model: LumusModel) {
    if (ui.portal?.fetched != 0L) return
    item(key = "portal") {
        if (ui.portalPhase == PortalPhase.Idle) {
            Banner("Chưa có thời khoá biểu cho học kỳ này.", "Lấy từ Portal", onAction = model::startPortal)
        } else {
            Muted("Đang cập nhật thời khoá biểu…", Modifier.padding(vertical = 8.dp))
        }
    }
}

@Composable
fun WeekScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val selected = ui.selectedDay ?: return
    val now = now()
    val today = LocalDate.now()
    val days = remember(selected, ui.month) { visibleDays(selected, ui.month) }
    val palette = remember(ui.termSubjects) { subjectPalette(ui.termSubjects) }
    val events = remember(ui.week, ui.agenda, ui.personal, ui.exams, ui.google, today) { calendarEvents(ui) }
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
        BlockSheet(event, now, { detail = null }) {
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
        DaySheet(
            sheetDay = sheetDay,
            rows = sheetRows,
            keys = sheetKeys,
            now = now,
            palette = palette,
            canAdd = canAddForSheet,
            editingExam = sheetEditingExam,
            onToggleExam = { key -> sheetEditingExam = if (sheetEditingExam == key) null else key },
            onAdd = { addingDay = sheetDay },
            onEditGoogle = { editingGoogle = it },
            onOpenLink = { openLink(context, it) },
            model = model,
            dismiss = { openDay = null },
        )
    }
    LaunchedEffect(reveal, selected) {
        val event = reveal ?: return@LaunchedEffect
        if (dayOf(event.at) != selected) return@LaunchedEffect
        editing = event.exam?.key
        // The controls, grid and day header precede the optional add button and agenda.
        val examIndex = rows.indexOf(event)
        val target = if (editing != null && examIndex >= 0) 3 + (if (canAdd) 1 else 0) + examIndex else 2
        listState.animateScrollToItem(target)
        reveal = null
    }
    val reduced = LocalReducedMotion.current
    val view = LocalView.current
    Column(modifier.fillMaxSize()) {
        Segmented(
            listOf("Tuần", "Tháng"),
            if (ui.month) 1 else 0,
            { openDay = null; model.showCalendar(selected, it == 1) },
            Modifier.padding(horizontal = Gutter).padding(top = 4.dp, bottom = 4.dp),
        )
        AnimatedContent(
            targetState = ui.month,
            modifier = Modifier.weight(1f).fillMaxWidth(),
            transitionSpec = {
                fadeIn(tween(fadeDuration(Motion.MediumMs, reduced))) togetherWith
                    fadeOut(tween(fadeDuration(120, reduced)))
            },
            label = "calendarMode",
        ) { isMonth ->
            if (!isMonth) {
                Column(Modifier.fillMaxSize().padding(horizontal = Gutter).padding(bottom = 4.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton({ performLightHaptic(view); shift(-1) }) { Icon(icon("left"), "Tuần trước") }
                    Text(
                        weekTitle(days.first()),
                        Modifier.weight(1f),
                        textAlign = TextAlign.Center,
                        fontWeight = FontWeight.SemiBold,
                    )
                    if (today !in days) {
                        LButton("Hôm nay", { model.showCalendar(today) }, kind = Kind.Quiet)
                    }
                    IconButton({ performLightHaptic(view); shift(1) }) { Icon(icon("right"), "Tuần sau") }
                }
                if (ui.portal?.ctda == true) {
                    Spacer(Modifier.height(4.dp))
                    Banner(
                        "Thời khoá biểu CTĐA của khoa CNTT",
                        if (ui.pdfLoading) "Đang tải…" else "TKB (PDF)",
                    ) { model.timetableDocument { openFile(context, it, model::notify) } }
                    Spacer(Modifier.height(4.dp))
                }
                Group(Modifier.weight(1f).fillMaxWidth()) {
                    AnimatedContent(
                        targetState = days.first() to days,
                        contentKey = { it.first },
                        transitionSpec = {
                            directionalSlideTransition(dateDirection(initialState.first, targetState.first), reduced, 0.08f, Motion.MediumMs)
                        },
                        label = "weekGridRange",
                    ) { (_, weekDays) ->
                        WeekTimetableGrid(
                            days = weekDays,
                            selected = selected,
                            events = events,
                            palette = palette,
                            now = now,
                            modifier = Modifier.fillMaxSize(),
                            choose = { date ->
                                model.showCalendar(date)
                                openDay = date
                            },
                            open = { detail = it },
                        )
                    }
                }
                CalendarLegend()
            }
        } else {
            FadingList(
                Modifier.fillMaxSize(),
                state = listState,
                contentPadding = PaddingValues(start = Gutter, end = Gutter, top = 2.dp, bottom = 32.dp),
            ) {
                item("controls") {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        IconButton({ performLightHaptic(view); shift(-1) }) { Icon(icon("left"), "Tháng trước") }
                        Text("Tháng ${selected.monthValue}, ${selected.year}",
                            Modifier.weight(1f), textAlign = TextAlign.Center, fontWeight = FontWeight.SemiBold)
                        IconButton({ performLightHaptic(view); shift(1) }) { Icon(icon("right"), "Tháng sau") }
                    }
                    if (ui.portal?.ctda == true) {
                        Spacer(Modifier.height(6.dp))
                        Banner(
                            "Thời khoá biểu CTĐA của khoa CNTT",
                            if (ui.pdfLoading) "Đang tải…" else "TKB (PDF)",
                        ) { model.timetableDocument { openFile(context, it, model::notify) } }
                    }
                }
                item("calendar") {
                    Group {
                        AnimatedContent(
                            targetState = selected.withDayOfMonth(1) to days,
                            contentKey = { it.first },
                            transitionSpec = {
                                directionalSlideTransition(dateDirection(initialState.first, targetState.first), reduced, 0.08f, Motion.MediumMs)
                            },
                            label = "monthGridRange",
                        ) { (_, monthDays) ->
                            CalendarGrid(monthDays, selected, events) { model.showCalendar(it) }
                        }
                    }
                }
                item("day") {
                    SectionHeader(day(selected), if (today != selected) "Hôm nay" else null) { model.showCalendar(today) }
                }
                if (canAdd) item("add") {
                    LButton("Thêm sự kiện", { addingDay = selected }, kind = Kind.Tint, leading = icon("plus"))
                }
                if (rows.isEmpty() && ui.week.isNotEmpty()) item("empty") { Empty("today", "Ngày này không có sự kiện.") }
                dayAgendaItems(
                    rows = rows,
                    keys = keys,
                    now = now,
                    palette = palette,
                    editingExam = editing,
                    onToggleExam = { key -> editing = if (editing == key) null else key },
                    onEditGoogle = { editingGoogle = it },
                    onOpenLink = { openLink(context, it) },
                    model = model,
                )
            }
        }
        }
    }
}

private fun LazyListScope.dayAgendaItems(
    rows: List<CalendarItem>,
    keys: List<String>,
    now: Long,
    palette: Map<String, Int>,
    editingExam: String?,
    onToggleExam: (String) -> Unit,
    onEditGoogle: (GoogleEvent) -> Unit,
    onOpenLink: (String) -> Unit,
    model: LumusModel,
) {
    itemsIndexed(rows, key = { i, _ -> keys[i] }) { i, event ->
        val first = i == 0
        val last = i == rows.lastIndex
        event.google?.let { ev ->
            val allDay = ev.start.length == 10
            TimelineRow(
                time = if (allDay) "Cả ngày" else ev.start.substring(11, 16),
                below = if (allDay) null else ev.end.substring(11, 16),
                title = ev.title,
                subtitle = listOf(ev.source, ev.location).filter(String::isNotBlank).joinToString(", "),
                first = first,
                last = last,
                onClick = if (ev.editable) ({ onEditGoogle(ev) }) else if (ev.link.isNotEmpty()) ({ onOpenLink(ev.link) }) else null,
            )
        }
        event.lesson?.let { LessonRow(it, now, first, last, palette) }
        event.deadline?.let { DeadlineRow(it, model, now, false, first, last) }
        event.exam?.let { exam ->
            val reduced = LocalReducedMotion.current
            ExamTimeline(exam, now, false, first, last) { onToggleExam(exam.key) }
            AnimatedVisibility(
                visible = editingExam == exam.key,
                enter = expandSectionEnter(reduced),
                exit = shrinkSectionExit(reduced),
            ) {
                Group(Modifier.padding(top = 4.dp, bottom = 8.dp)) { ExamEditor(exam, model) { onToggleExam(exam.key) } }
            }
        }
    }
}

@Composable
private fun DaySheet(
    sheetDay: LocalDate,
    rows: List<CalendarItem>,
    keys: List<String>,
    now: Long,
    palette: Map<String, Int>,
    canAdd: Boolean,
    editingExam: String?,
    onToggleExam: (String) -> Unit,
    onAdd: () -> Unit,
    onEditGoogle: (GoogleEvent) -> Unit,
    onOpenLink: (String) -> Unit,
    model: LumusModel,
    dismiss: () -> Unit,
) {
    ChoiceSheet(day(sheetDay), dismiss) {
        if (canAdd) item("add") {
            LButton("Thêm sự kiện", onAdd, Modifier.fillMaxWidth().padding(bottom = 8.dp), kind = Kind.Tint, leading = icon("plus"))
        }
        if (rows.isEmpty()) item("empty") {
            Empty("today", "Ngày này không có sự kiện.")
        }
        dayAgendaItems(
            rows = rows,
            keys = keys,
            now = now,
            palette = palette,
            editingExam = editingExam,
            onToggleExam = onToggleExam,
            onEditGoogle = onEditGoogle,
            onOpenLink = onOpenLink,
            model = model,
        )
    }
}

@Composable
private fun BlockSheet(event: CalendarItem, now: Long, dismiss: () -> Unit, open: () -> Unit) {
    val lesson = event.lesson
    val exam = event.exam
    val title = lesson?.name ?: exam?.name ?: return
    val (status, colors) = when {
        exam != null -> "Lịch thi" to lumus.urgent
        lesson!!.off -> "Nghỉ" to PillColors(lumus.well, lumus.secondary)
        now < lesson.start -> "Sắp học" to lumus.active
        now < lesson.end -> "Đang học" to lumus.active
        else -> "Đã học" to lumus.submitted
    }
    ChoiceSheet(title, dismiss) {
        item("details") {
            Column(
                Modifier.padding(vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                StatusPill(status, colors)
                Text(day(dayOf(event.at)), style = MaterialTheme.typography.titleMedium)
                val end = lesson?.end ?: (event.at + 3600)
                Text("${clockText(event.at)}–${clockText(end)}")
                if (exam != null) Muted("Giờ kết thúc dự kiến", small = true)
                val details = lesson?.details ?: examDetails(requireNotNull(exam))
                if (details.isNotBlank()) Text(details)
                LButton(if (exam == null) "Xem lịch ngày" else "Đổi ca thi", open, Modifier.fillMaxWidth())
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
                title = { Text(if (ctda) "Portal CTĐA · CNTT" else "Portal HCMUS") },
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
