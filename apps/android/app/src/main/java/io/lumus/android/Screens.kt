package io.lumus.android

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.FacultyInfo
import uniffi.lumus_core.LoginRequest
import uniffi.lumus_core.SiteInfo

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LumusScreen(model: LumusModel, onClose: () -> Unit) {
    val ui by model.ui.collectAsStateWithLifecycle()
    BackHandler {
        if (ui.tour != null) model.endTour()
        else if (ui.portalPhase == PortalPhase.Login) model.closePortal()
        else if (!model.goBack()) onClose()
    }
    // Resize the viewport itself so even the last field can scroll above the keyboard.
    Box(Modifier.fillMaxSize().imePadding()) {
        AppContent(ui, model)
        if (ui.portalPhase == PortalPhase.Login || ui.portalPhase == PortalPhase.Reading) {
            PortalScreen(model, ui.portalPhase == PortalPhase.Reading)
        }
        ui.tour?.let { TourOverlay(it, model) }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun AppContent(ui: UiState, model: LumusModel) {
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(ui.message) {
        ui.message?.let {
            snackbar.showSnackbar(it)
            model.dismissMessage()
        }
    }

    val screen = ui.screen
    if (screen is Screen.Login) {
        LoginScreen(screen.site, screen.request, onBack = { model.goBack() }) { uri ->
            model.finishLogin(screen.site, screen.request, uri)
        }
        return
    }
    val (title, actions) = when (screen) {
        Screen.Home -> ui.tab.label to true
        Screen.Setup -> "Hồ sơ học tập" to false
        is Screen.Reader -> "Chi tiết thông báo" to false
        Screen.Notices -> "Thông báo" to false
        Screen.Settings -> "Cài đặt" to false
        Screen.Alerts -> "Cài đặt thông báo" to false
        Screen.Week -> "Lịch" to false
        is Screen.Detail -> "Chi tiết" to false
        is Screen.Task -> (if (screen.task.id == 0uL) "Thêm việc" else "Việc cá nhân") to false
        is Screen.Subject -> "Môn học" to false
        is Screen.Login -> "" to false
        is GuideScreen -> guideTitle(screen) to false
    }
    val keyboardOpen = WindowInsets.isImeVisible
    Scaffold(
        topBar = {
            Column {
            TopAppBar(
                title = { Text(title, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis, style = if (actions) MaterialTheme.typography.headlineSmall else MaterialTheme.typography.titleLarge) },
                navigationIcon = {
                    if (screen != Screen.Home && !((screen == Screen.Setup || screen == GuideScreen.Intro) && ui.studies?.ready != true)) {
                        IconButton(onClick = { model.goBack() }) { Icon(icon("left"), "Quay lại") }
                    }
                },
                actions = {
                    if (actions) {
                        if (ui.tab != Tab.TODAY && ui.tab != Tab.NEWS) {
                            IconButton(onClick = { model.search(if (ui.query == null) "" else null) }) {
                                if (ui.query == null) Icon(icon("search"), "Tìm kiếm")
                                else Icon(icon("close"), "Đóng tìm kiếm")
                            }
                        }
                        if (ui.tab == Tab.TODAY || ui.tab == Tab.DEADLINES) {
                            FilledIconButton(onClick = { model.newTask() }) { Icon(icon("plus"), "Thêm việc") }
                        }
                        IconButton(onClick = { model.go(Screen.Notices) }, Modifier.tourSpot(TourSpot.BELL)) { Icon(icon("bell"), "Thông báo") }
                        IconButton(onClick = { model.go(Screen.Settings) }, Modifier.tourSpot(TourSpot.GEAR)) { Icon(icon("gear"), "Cài đặt") }
                    }
                },
            )
            if (ui.sample) SampleBar(model)
            }
        },
        bottomBar = {
            if (screen == Screen.Home && !keyboardOpen) NavigationBar {
                for (tab in Tab.entries) {
                    NavigationBarItem(
                        selected = ui.tab == tab,
                        onClick = { model.selectTab(tab) },
                        modifier = when (tab) {
                            Tab.SUBJECTS -> Modifier.tourSpot(TourSpot.TAB_SUBJECTS)
                            Tab.EXAMS -> Modifier.tourSpot(TourSpot.TAB_EXAMS)
                            else -> Modifier
                        },
                        icon = { Icon(tabIcon(tab), contentDescription = null) },
                        label = { Text(tab.label, maxLines = 1, style = MaterialTheme.typography.labelSmall) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = MaterialTheme.colorScheme.primary,
                            selectedTextColor = MaterialTheme.colorScheme.primary,
                            indicatorColor = MaterialTheme.colorScheme.primaryContainer,
                        ),
                    )
                }
            }
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        val inner = Modifier.padding(padding).padding(bottom = if (keyboardOpen) 12.dp else 0.dp).fillMaxSize()
        when (screen) {
            Screen.Setup -> SetupScreen(ui.faculties, ui.studies, inner, model::saveChoice)
            Screen.Home -> {
                AskForNotifications()
                val updates = (LocalContext.current.applicationContext as LumusApp).updates
                LaunchedEffect(ui.sample) { if (!ui.sample) updates.auto() }
                Column(inner) {
                    updates.latest?.takeIf { it != updates.dismissed }?.let { v ->
                        Box(Modifier.padding(horizontal = Gutter)) {
                            val context = LocalContext.current
                            Banner("Lumus $v đã có, bạn đang dùng ${updates.current}.", "Mở trang tải", onDismiss = updates::dismiss) { openLink(context, updates.page) }
                        }
                    }
                    ui.query?.let { query ->
                        Box(Modifier.padding(horizontal = Gutter)) {
                            SearchField(query, model::search, "Tìm trong ${ui.tab.label}")
                        }
                    }
                    val page = Modifier.fillMaxSize()
                    when (ui.tab) {
                        Tab.TODAY -> TodayTab(ui, page, model)
                        Tab.DEADLINES -> DeadlinesTab(ui, page, model)
                        Tab.SUBJECTS -> SubjectsTab(ui, page, model)
                        Tab.EXAMS -> ExamsTab(ui, page, model)
                        Tab.NEWS -> NewsTab(ui, page, model)
                    }
                }
            }
            is Screen.Reader -> Reader(screen.notice, ui, inner, model)
            Screen.Notices -> NoticesScreen(ui, inner, model)
            Screen.Settings -> SettingsScreen(ui, inner, model)
            Screen.Alerts -> AlertsScreen(ui, inner, model)
            Screen.Week -> WeekScreen(ui, inner, model)
            is Screen.Task -> TaskScreen(screen.task, screen.reminder, ui, inner, model)
            is Screen.Subject -> SubjectScreen(screen.info, ui, inner, model)
            is Screen.Detail -> DetailScreen(
                ui.agenda?.items?.firstOrNull { it.site == screen.item.site && it.id == screen.item.id } ?: screen.item,
                inner, model,
            )
            is GuideScreen -> GuideContent(screen, inner, model)
            is Screen.Login -> Unit
        }
    }
}

@Composable
private fun StudyField(
    label: String,
    options: Map<String, String>,
    selected: String?,
    optional: Boolean = true,
    onPick: (String?) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    Group {
        GroupRow(options[selected] ?: label, onClick = { open = true }, trailing = { Icon(icon("down"), null) })
    }
    if (open) ChoiceSheet(label, { open = false }) {
        if (optional) item { ChoiceRow("Chưa chọn", selected == null) { open = false; onPick(null) } }
        items(options.keys.toList()) { key ->
            ChoiceRow(options.getValue(key), key == selected) { open = false; onPick(key) }
        }
    }
}

@Composable
fun SetupScreen(
    faculties: List<FacultyInfo>,
    saved: uniffi.lumus_core.StudiesInfo?,
    modifier: Modifier,
    onSave: (String, String?, String?) -> Unit,
) {
    var faculty by rememberSaveable { mutableStateOf(saved?.faculty) }
    var major by rememberSaveable { mutableStateOf(saved?.major) }
    var program by rememberSaveable { mutableStateOf(saved?.program) }
    val chosen = faculties.firstOrNull { it.key == faculty }
    // Without a major, any program of the faculty is allowed, as on the desktop.
    val programs = chosen?.majors
        ?.filter { major == null || it.name == major }
        ?.flatMap { it.programs }
        ?.distinctBy { it.key }
        .orEmpty()
    Column(modifier.verticalScroll(rememberScrollState()).padding(pagePadding())) {
        SectionHeader("Khoa")
        StudyField("Chọn khoa", faculties.associate { it.key to it.name }, faculty, optional = false) {
            if (faculty != it) {
                faculty = it
                major = null
                program = null
            }
        }
        if (chosen != null && chosen.majors.isNotEmpty()) {
            SectionHeader("Ngành")
            StudyField("Chọn ngành", chosen.majors.associate { it.name to it.name }, major) { name ->
                major = name
                val next = chosen.majors.firstOrNull { it.name == name }
                if (next != null && next.programs.none { it.key == program }) program = null
            }
        }
        if (programs.isNotEmpty()) {
            SectionHeader("Chương trình")
            StudyField("Chọn chương trình", programs.associate { it.key to it.name }, program) { program = it }
        }
        LButton(
            "Lưu", { faculty?.let { onSave(it, major, program) } },
            Modifier.fillMaxWidth().padding(top = 24.dp), enabled = chosen != null,
        )
    }
}

@Composable
private fun AskForNotifications() {
    if (Build.VERSION.SDK_INT < 33) return
    val context = LocalContext.current
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    LaunchedEffect(Unit) {
        if (ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
}

fun openLink(context: android.content.Context, url: String) {
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    } catch (_: android.content.ActivityNotFoundException) {
    }
}

@Composable
fun DetailScreen(d: Deadline, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    Column(modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(d.title, style = MaterialTheme.typography.headlineSmall)
        if (d.course.isNotBlank()) Muted(d.course)
        Group {
            Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(if (d.quiz) "Đóng bài kiểm tra" else "Hạn nộp", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(dueText(d.due), style = MaterialTheme.typography.titleMedium)
                StatusLabel(d)
            }
        }
        if (d.page.isNotEmpty()) {
            LButton("Mở trên Courses", { openLink(context, d.page) }, Modifier.fillMaxWidth(), leading = icon("open"))
        }
        SubmitEntry(d, model)
        val description = remember(d) { detailDescription(d) }
        if (description.isNotBlank()) {
            androidx.compose.foundation.text.selection.SelectionContainer { Text(description) }
        }
        if (d.links.isNotEmpty()) {
            GroupOf(d.links) { link ->
                GroupRow(
                    link.name, Uri.parse(link.url).host,
                    onClick = { openLink(context, link.url) },
                    titleColor = MaterialTheme.colorScheme.primary,
                    trailing = { Icon(icon("open"), null) },
                )
            }
        }
    }
}

@Composable
fun NoticesScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val inbox = ui.inbox
    if (inbox.items.isEmpty()) {
        Column(modifier) { Empty("bell", "Chưa có thông báo nào.") }
        return
    }
    LazyColumn(modifier, contentPadding = PaddingValues(bottom = 32.dp)) {
        if (inbox.items.any { it !in inbox.read }) item {
            LButton("Đánh dấu tất cả đã đọc", { model.noticeAction(NoticeAction.ReadAll) }, kind = Kind.Quiet)
        }
        itemsIndexed(inbox.items) { index, n ->
            if (index > 0) Hairline(Modifier.padding(horizontal = Gutter))
            val labels = listOfNotNull(if (n in inbox.pinned) "Đã ghim" else null, if (n !in inbox.read) "Chưa đọc" else null)
            if (labels.isNotEmpty()) Text(labels.joinToString(", "), Modifier.padding(start = Gutter, top = 10.dp),
                color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelMedium)
            NoticeRow(n) { model.readNotice(n) }
        }
    }
}

@Composable
private fun Reader(n: uniffi.lumus_core.NoticeInfo, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    var confirm by remember { mutableStateOf(false) }
    if (confirm) androidx.compose.material3.AlertDialog(
        onDismissRequest = { confirm = false },
        title = { Text("Xoá khỏi hộp thông báo?") },
        confirmButton = { TextButton({ confirm = false; model.noticeAction(NoticeAction.Delete, n) }) { Text("Xoá") } },
        dismissButton = { TextButton({ confirm = false }) { Text("Huỷ") } },
    )
    val pinned = n in ui.inbox.pinned
    val read = n in ui.inbox.read
    LazyColumn(modifier, contentPadding = pagePadding()) {
        item { Muted(n.kind + ", " + dueText(n.at)) }
        item { Text(n.body, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(vertical = 12.dp)) }
        item {
            Row {
                LButton(if (pinned) "Bỏ ghim" else "Ghim", {
                    model.noticeAction(if (pinned) NoticeAction.Unpin else NoticeAction.Pin, n)
                }, kind = Kind.Quiet)
                LButton(if (read) "Đánh dấu chưa đọc" else "Đã đọc", {
                    model.noticeAction(if (read) NoticeAction.Unread else NoticeAction.Read, n)
                }, kind = Kind.Quiet)
            }
        }
        if (n.content.isNotBlank() && n.content != n.body) item { Text(n.content) }
        if (n.link.startsWith("https://") || n.link.startsWith("http://")) item {
            LButton("Mở nguồn", { openLink(context, n.link) }, kind = Kind.Tint)
        }
        item { TextButton({ confirm = true }) { Text("Xoá thông báo", color = MaterialTheme.colorScheme.error) } }
    }
}

@Composable
fun SettingsScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val faculty = ui.faculties.firstOrNull { it.key == ui.studies?.faculty }
    val program = faculty?.majors?.flatMap { it.programs }?.firstOrNull { it.key == ui.studies?.program }
    val portal = ui.portal?.takeIf { it.fetched > 0 }
    val major = ui.studies?.major?.takeUnless { it.equals(faculty?.name, ignoreCase = true) }
    Column(modifier.verticalScroll(rememberScrollState()).padding(pagePadding())) {
        SectionHeader("Hồ sơ học tập")
        Group {
            GroupRow(
                faculty?.name ?: "Chọn khoa",
                listOfNotNull(major, program?.name).joinToString(", "),
                onClick = { model.go(Screen.Setup) }, leading = { Icon(icon("cap"), null) }, chevron = true,
            )
        }
        SectionHeader("Courses")
        GroupOf(ui.sites, Modifier.tourSpot(TourSpot.COURSES)) { site ->
            GroupRow(site.name) {
                if (site.signedIn) LButton("Đăng xuất", { model.signOut(site) }, kind = Kind.Quiet)
                else LButton("Đăng nhập", { model.startLogin(site) }, kind = Kind.Tint)
            }
        }
        Box(Modifier.tourSpot(TourSpot.GOOGLE)) { GoogleSettings(ui, model) }
        SectionHeader("Portal")
        Group(Modifier.tourSpot(TourSpot.PORTAL)) {
            GroupRow(
                if (portal == null) "Thời khoá biểu" else "Xem thời khoá biểu",
                if (portal == null) "Mỗi học kỳ lấy một lần" else
                    listOfNotNull(
                        portal.terms.takeIf { it.isNotEmpty() }?.joinToString(prefix = "HK "),
                        "Đã lấy ngày ${dateText(portal.fetched)}",
                    ).joinToString("\n"),
                onClick = if (portal != null) ({ model.openWeek() }) else null,
            ) {
                if (ui.portalPhase == PortalPhase.Idle) {
                    LButton(if (portal == null) "Lấy từ Portal" else "Lấy lại", model::startPortal, kind = Kind.Tint)
                } else {
                    Muted("Đang tải…", Modifier.padding(end = 8.dp), small = true)
                }
            }
        }
        SectionHeader("Tuỳ chọn")
        Group {
            val app = LocalContext.current.applicationContext as LumusApp
            var expanded by remember { mutableStateOf(false) }
            GroupRow("Giao diện", onClick = { expanded = true }, leading = { Icon(icon("moon"), null) }) {
                Muted(app.themeMode.label)
                Box {
                    Icon(icon("down"), null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                        for (mode in ThemeMode.entries) {
                            DropdownMenuItem(
                                text = { Text(mode.label) },
                                trailingIcon = {
                                    if (app.themeMode == mode) Icon(icon("done"), "Đã chọn", tint = MaterialTheme.colorScheme.primary)
                                },
                                onClick = { expanded = false; app.selectTheme(mode) },
                            )
                        }
                    }
                }
            }
            Hairline(start = Gutter)
            Box(Modifier.tourSpot(TourSpot.ALERTS)) {
                GroupRow(
                    "Thông báo", "Mốc nhắc, giờ yên lặng và tự cập nhật",
                    onClick = { model.go(Screen.Alerts) }, leading = { Icon(icon("bell"), null) }, chevron = true,
                )
            }
            if (!ui.sample) {
                Hairline(start = Gutter)
                UpdateAndFeedbackRows()
            }
        }
        if (!ui.sample) AccountsSection(model)
        GuideSettings(model)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun LoginScreen(site: SiteInfo, request: LoginRequest, onBack: () -> Unit, onToken: (String) -> Unit) {
    var done by remember { mutableStateOf(false) }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Courses ${site.name}") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(icon("close"), "Huỷ đăng nhập") } },
            )
        },
    ) { padding ->
        AndroidView(
            modifier = Modifier.padding(padding).fillMaxSize(),
            factory = { context ->
                WebView(context).apply {
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    webViewClient = object : WebViewClient() {
                        // Moodle hands the token back as a link to <scheme>://token=…, caught here
                        // so no other app on the phone (such as the Moodle app) receives it.
                        override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean {
                            val url = req.url.toString()
                            if (url.startsWith(request.scheme + "://")) {
                                if (!done) {
                                    done = true
                                    onToken(url)
                                }
                                return true
                            }
                            return !(url.startsWith("https://") || url.startsWith("http://"))
                        }
                    }
                    loadUrl(request.url)
                }
            },
        )
    }
}

