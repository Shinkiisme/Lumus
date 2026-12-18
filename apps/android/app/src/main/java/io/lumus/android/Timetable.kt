package io.lumus.android

import android.annotation.SuppressLint
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.view.View
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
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

@Composable
fun LessonRow(l: LessonInfo, now: Long, first: Boolean, last: Boolean) {
    val held = !l.off && now >= l.start && now < l.end
    TimelineRow(
        time = clockText(l.start), below = clockText(l.end),
        title = l.name, subtitle = l.details,
        remain = if (held) "Đang học" else if (l.off) "Nghỉ" else "",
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
            Muted("Đang cập nhật thời khoá biểu…")
        }
    }
}

@Composable
fun WeekScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val selected = ui.selectedDay ?: return
    val now = now()
    val today = LocalDate.now()
    val days = visibleDays(selected, ui.month)
    val events = remember(ui.week, ui.agenda, ui.personal, ui.exams, ui.google) { calendarEvents(ui) }
    val rows = events[selected].orEmpty()
    val context = androidx.compose.ui.platform.LocalContext.current
    var editing by remember(selected) { mutableStateOf<String?>(null) }
    var editingGoogle by remember(selected) { mutableStateOf<GoogleEvent?>(null) }
    var adding by remember(selected) { mutableStateOf(false) }
    if (adding) GoogleEditor(model, selected, null) { adding = false }
    editingGoogle?.let { ev -> GoogleEditor(model, selected, ev) { editingGoogle = null } }
    fun shift(n: Long) = model.showCalendar(if (ui.month) selected.plusMonths(n) else selected.plusWeeks(n))
    LazyColumn(modifier, contentPadding = pagePadding()) {
        item {
            Segmented(listOf("Tuần", "Tháng"), if (ui.month) 1 else 0, { model.showCalendar(selected, it == 1) })
            Spacer(Modifier.height(6.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton({ shift(-1) }) { Icon(icon("left"), if (ui.month) "Tháng trước" else "Tuần trước") }
                Text(if (ui.month) "Tháng ${selected.monthValue}, ${selected.year}" else weekTitle(days.first()),
                    Modifier.weight(1f), textAlign = TextAlign.Center, fontWeight = FontWeight.SemiBold)
                IconButton({ shift(1) }) { Icon(icon("right"), if (ui.month) "Tháng sau" else "Tuần sau") }
            }
            CalendarGrid(days, selected, events) { model.showCalendar(it) }
            SectionHeader(day(selected), if (today != selected) "Hôm nay" else null) { model.showCalendar(today) }
        }
        if (ui.google.target.isNotEmpty() && selected >= today.minusDays(1) && selected <= today.plusDays(35)) item {
            LButton("Thêm sự kiện", { adding = true }, kind = Kind.Quiet)
        }
        if (rows.isEmpty() && ui.week.isNotEmpty()) item { Empty("today", "Ngày này không có sự kiện.") }
        itemsIndexed(rows) { i, event ->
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
                    onClick = if (ev.editable) ({ editingGoogle = ev }) else if (ev.link.isNotEmpty()) ({ openLink(context, ev.link) }) else null,
                )
            }
            event.lesson?.let { LessonRow(it, now, first, last) }
            event.deadline?.let { DeadlineRow(it, model, now, false, first, last) }
            event.exam?.let { exam ->
                ExamTimeline(exam, now, false, first, last) {
                    editing = if (editing == exam.key) null else exam.key
                }
                if (editing == exam.key) Group(Modifier.padding(top = 4.dp, bottom = 8.dp)) { ExamEditor(exam, model) { editing = null } }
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
    val script = remember { portalScript() }
    val supported = remember { WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER) }
    // Keep the same WebView mounted while Portal fetches the tables.
    Scaffold(
        modifier = if (reading) Modifier.size(0.dp) else Modifier.fillMaxSize(),
        topBar = {
            TopAppBar(
                title = { Text("Portal HCMUS") },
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
                        WebViewCompat.addWebMessageListener(this, "ipc", setOf(PORTAL)) { _, message, _, mainFrame, _ ->
                            val body = message.data
                            if (!mainFrame || done || body == null) return@addWebMessageListener
                            if (body == "show" && model.ui.value.portalPhase == PortalPhase.Reading) {
                                loadUrl("$PORTAL/")
                            }
                            done = body != "hide" && body != "show"
                            model.portalMessage(if (body.length <= LIMIT) body else """{"error":"size"}""")
                        }
                        webViewClient = object : WebViewClient() {
                            override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean =
                                !allowedPortalUrl(req.url.toString())

                            override fun onPageFinished(view: WebView, url: String) {
                                if (!done && url.startsWith("$PORTAL/")) {
                                    if (url.substringBefore('?').endsWith("/login.aspx", ignoreCase = true)) {
                                        model.portalMessage("show")
                                    }
                                    view.evaluateJavascript(
                                        "document.querySelector('input[type=password]')?.scrollIntoView({block:'nearest',inline:'center'})",
                                        null,
                                    )
                                    view.evaluateJavascript(script, null)
                                }
                            }
                        }
                        loadUrl("$PORTAL/")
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
