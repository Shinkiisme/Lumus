package io.lumus.android

import android.Manifest
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.runtime.derivedStateOf
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.foundation.lazy.rememberLazyListState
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
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.ui.platform.LocalView
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import uniffi.lumus_core.examMask
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.foundation.clickable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.FacultyInfo
import uniffi.lumus_core.LoginRequest
import uniffi.lumus_core.SiteInfo

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun LumusScreen(model: LumusModel, launchedFromLink: Boolean = false, onClose: () -> Unit) {
    val ui by model.ui.collectAsStateWithLifecycle()
    val app = LocalContext.current.applicationContext as LumusApp
    val reduced = LocalReducedMotion.current
    var splashDismissed by rememberSaveable { mutableStateOf(launchedFromLink || reduced) }
    var contentMounted by rememberSaveable { mutableStateOf(false) }
    val showSplash = !splashDismissed && !reduced
    val shouldMountContent = !showSplash || contentMounted
    val interceptBack = ui.portalPhase == PortalPhase.Login ||
        ((ui.screen == Screen.Home || ui.screen == Screen.Exams) && ui.query != null) ||
        ui.canGoBack ||
        (ui.sample && ui.screen == Screen.Home)
    BackHandler(enabled = interceptBack && !showSplash) {
        when {
            ui.portalPhase == PortalPhase.Login -> model.closePortal()
            (ui.screen == Screen.Home || ui.screen == Screen.Exams) && ui.query != null -> model.search(null)
            ui.canGoBack -> if (!model.goBack()) onClose()
            ui.sample -> model.exitSample()
            else -> if (!model.goBack()) onClose()
        }
    }
    // Resize the viewport itself so even the last field can scroll above the keyboard.
    Box(Modifier.fillMaxSize().imePadding()) {
        if (shouldMountContent) {
            CompositionLocalProvider(LocalClassroom provides ui.classroom, LocalCaptureTime provides ui.captureAt, LocalReportModel provides model, LocalSample provides ui.sample) {
                val now = now()
                val today = dayOf(now)
                val lessons = remember(ui.lessonsAhead, today) {
                    ui.lessonsAhead.firstOrNull { it.date == today.toString() }?.lessons.orEmpty()
                        .filterNot { it.off }.map { it.start..it.end }
                }
                val open = remember(ui.agenda, ui.completed, ui.personal, now) {
                    dueOn(allDeadlines(ui, now), today, now).isNotEmpty()
                }
                val eaten = remember(ui.completed, ui.personal) {
                    ui.completed.filterTo(mutableSetOf()) { it.startsWith("d:") }.apply {
                        for (task in ui.personal) if (task.done) add(task.id.toString())
                    }
                }
                DomBox(
                    page = screenTransitionKey(ui.screen) + ui.tab.name,
                    shown = !WindowInsets.isImeVisible && (ui.screen == Screen.Home || ui.screen is Screen.Detail || ui.screen is Screen.Subject),
                    mood = domMood(now, lessons, open), eaten = eaten, last = !open,
                    frozen = ui.captureAt != null && !ui.captureLive,
                    onRefresh = { model.refresh(); model.loadExams(false) },
                ) { AppContent(ui, model) }
                ui.submit?.let { SubmitSheet(it, model, ui.sample) }
                ui.editing?.let { EditSheet(it, model) }
            }
            if (ui.portalPhase == PortalPhase.Login || ui.portalPhase == PortalPhase.Reading) {
                PortalScreen(model, ui.portalPhase == PortalPhase.Reading)
            }
        } else {
            Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background))
        }
        LaunchSplashOverlay(
            visible = showSplash,
            contentMounted = shouldMountContent,
            onMountContent = { contentMounted = true },
            onFinished = {
                contentMounted = true
                splashDismissed = true
            },
        )
    }
}

private data class ScreenFrame(val screen: Screen, val depth: Int)

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun AppContent(ui: UiState, model: LumusModel) {
    val stage = LocalDom.current
    val snackbar = remember { SnackbarHostState() }
    val reduced = LocalReducedMotion.current
    LaunchedEffect(ui.undo) {
        ui.undo?.let {
            val result = snackbar.showSnackbar(it.text, "Hoàn tác", duration = SnackbarDuration.Long)
            val undo = result == SnackbarResult.ActionPerformed
            if (undo && it.task != null) stage?.snack?.takeIf { snack -> snack.key == it.task }?.let { snack ->
                stage.snack = snack.copy(time = seconds(), undo = true)
            }
            model.settleUndo(it, undo)
        }
    }
    LaunchedEffect(ui.message) {
        ui.message?.let {
            snackbar.showSnackbar(it)
            model.dismissMessage()
        }
    }

    LaunchedEffect(ui.incoming, ui.screen, ui.bootReady, ui.submit, ui.portalPhase) {
        if (ui.incoming != null && ui.bootReady && ui.screen == Screen.Home &&
            ui.submit == null && ui.portalPhase == PortalPhase.Idle) model.openIncoming()
    }
    LaunchedEffect(ui.shortcut, ui.bootReady) { if (ui.bootReady) model.runShortcut() }
    val screen = ui.screen
    if (screen is Screen.Login) {
        LoginScreen(screen.site, screen.request, onBack = { model.goBack() }) { uri ->
            model.finishLogin(screen.site, screen.request, uri)
        }
        return
    }
    if (screen == Screen.Home) {
        val updates = (LocalContext.current.applicationContext as LumusApp).updates
        LaunchedEffect(ui.sample) { if (!ui.sample) updates.auto() }
    }
    var lastQuery by remember { mutableStateOf("") }
    if (ui.query != null) lastQuery = ui.query
    val title = when (screen) {
        is Screen.ScanReview -> "Kết quả quét"
        is Screen.Assistant -> (if (screen.ask) "Hỏi Lumus" else "Quét")
        Screen.Home -> ui.tab.label
        Screen.Setup -> "Hồ sơ học tập"
        Screen.Welcome, Screen.Connect -> ""
        is Screen.Reader, is Screen.Article, Screen.Notices, Screen.Settings, is Screen.Subject -> ""
        Screen.Alerts -> "Nhắc nhở và thông báo"
        Screen.Accounts -> "Dữ liệu trên máy"
        Screen.Week -> "Lịch"
        Screen.Exams -> "Lịch thi"
        is Screen.Detail -> "Chi tiết"
        is Screen.Task -> (if (screen.task.id == 0uL) "Thêm việc" else "Việc cá nhân")
        is Screen.Login -> ""
        is GuideScreen -> guideTitle(screen)
    }
    var missed by rememberSaveable(screenTransitionKey(screen)) { mutableStateOf(false) }
    val keyboardOpen = WindowInsets.isImeVisible
    val todayList = rememberLazyListState()
    val dueList = rememberLazyListState()
    // The button leaves while the page is read downwards and returns on the way up.
    var askShown by remember(screen, ui.tab) { mutableStateOf(true) }
    val askScroll = remember(screen, ui.tab) {
        object : NestedScrollConnection {
            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                if (kotlin.math.abs(consumed.y) > 1f) askShown = consumed.y > 0
                return Offset.Zero
            }
        }
    }
    Scaffold(
        floatingActionButton = {
            AnimatedVisibility(
                visible = screen == Screen.Home && !keyboardOpen && askShown,
                enter = fadeIn(tween(fadeDuration(Motion.FastMs, reduced))),
                exit = fadeOut(tween(fadeDuration(120, reduced))),
            ) { Box(Modifier.padding(end = Edge - 16.dp)) { AskButton { model.go(Screen.Assistant(ask = true)) } } }
        },
        topBar = {
            // The tabs and a task's page draw their own headers.
            if (screen is Screen.Article || screen is Screen.Reader || screen == Screen.Settings || screen == Screen.Notices || screen is Screen.Subject || screen is GuideScreen) {
                Row(Modifier.statusBarsPadding().page().padding(horizontal = 12.dp).heightIn(min = 46.dp), verticalAlignment = Alignment.CenterVertically) {
                    HeaderAction("left", "Quay lại") { model.goBack() }
                    Spacer(Modifier.weight(1f).height(46.dp).domGap())
                    if (screen is Screen.Reader) OverflowMenu(noticeMenu(screen.notice, ui, model) { missed = true })
                    if (screen is Screen.Article) {
                        val post = ui.currentPost(screen.post)
                        HeaderAction("bookmark", if (post.saved) "Bỏ lưu" else "Lưu tin", tint = if (post.saved) lumus.blue else lumus.ink) { model.bookmark(post.link) }
                        OverflowMenu(postActions(post, model) { missed = true })
                    }
                }
            } else if (screen != Screen.Home && screen !is Screen.Detail && screen != Screen.Welcome && screen != Screen.Connect) TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
                title = {
                    Text(title, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                },
                navigationIcon = {
                    if (screen != Screen.Welcome && !(screen == Screen.Setup && ui.studies?.ready != true)) {
                        IconButton(onClick = { model.goBack() }) { Icon(icon("left"), "Quay lại") }
                    }
                },
                actions = {
                    if (screen == Screen.Exams) {
                        IconButton(onClick = { model.search(if (ui.query == null) "" else null) }) {
                            if (ui.query == null) Icon(icon("search"), "Tìm kiếm")
                            else Icon(icon("close"), "Đóng tìm kiếm")
                        }
                        val context = LocalContext.current
                        OverflowMenu(
                            listOfNotNull(
                                MenuAction("Kế hoạch năm học", "file") { model.schoolDocument(false) { openFile(context, it, model::notify) } },
                                ui.exams?.let { book -> MenuAction("Xem lịch thi gốc", "open") { openLink(context, book.source) } },
                            ),
                        )
                    }
                    Spacer(Modifier.width(4.dp))
                },
            )
        },
        bottomBar = {
            val tabs = screen == Screen.Home && !keyboardOpen
            Column(Modifier.domFloor().then(if (tabs || keyboardOpen) Modifier else Modifier.navigationBarsPadding())) {
                if (ui.sample && ui.captureAt == null && !keyboardOpen) SampleBar(model)
                AnimatedVisibility(
                    visible = tabs,
                    enter = if (reduced) fadeIn(tween(fadeDuration(120, true)))
                    else slideInVertically(tween(Motion.MediumMs, easing = Motion.EmphasizedDecelerate)) { it / 2 } + fadeIn(tween(Motion.FastMs)),
                    exit = if (reduced) fadeOut(tween(fadeDuration(100, true)))
                    else slideOutVertically(tween(Motion.ExitMs, easing = Motion.EmphasizedAccelerate)) { it / 2 } + fadeOut(tween(120)),
                ) {
                    BottomBar(ui.tab) { model.selectTab(it) }
                }
            }
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        val inner = Modifier.padding(padding).padding(bottom = if (keyboardOpen) 12.dp else 0.dp).fillMaxSize()
        AnimatedContent(
            targetState = ScreenFrame(screen, ui.navDepth),
            contentKey = { screenTransitionKey(it.screen) },
            transitionSpec = { directionalScreenTransition(screenDirection(initialState.depth, targetState.depth), reduced) },
            label = "screenTransition",
        ) { frame ->
            val currentScreen = frame.screen
            when (currentScreen) {
                is Screen.ScanReview -> ScanReviewScreen(currentScreen, ui, model, inner)
                is Screen.Assistant -> IntelligenceScreen(currentScreen, ui, model, inner)
                Screen.Welcome -> WelcomeScreen(ui, Modifier.fillMaxSize().navigationBarsPadding(), model)
                Screen.Connect -> ConnectScreen(ui, Modifier.fillMaxSize().navigationBarsPadding(), model)
                Screen.Setup -> SetupScreen(ui.faculties, ui.studies, inner, model::saveChoice)
                Screen.Home -> CompositionLocalProvider(LocalHomeActions provides { HomeActions(ui, model) }) {
                    AnimatedContent(
                        targetState = ui.tab,
                        modifier = inner.nestedScroll(askScroll),
                        transitionSpec = { directionalSlideTransition(tabDirection(initialState, targetState), reduced, 0.06f, 180) },
                        label = "homeTab",
                    ) { activeTab ->
                        val page = Modifier.fillMaxSize()
                        val search: @Composable () -> Unit = {
                            if (ui.query == null) HeaderAction("search", "Tìm kiếm") { model.search("") }
                            else HeaderAction("close", "Đóng tìm kiếm") { model.search(null) }
                        }
                        val field: @Composable () -> Unit = {
                            AnimatedVisibility(
                                visible = ui.query != null,
                                enter = expandSectionEnter(reduced),
                                exit = shrinkSectionExit(reduced),
                            ) {
                                Box(Modifier.padding(horizontal = Edge, vertical = 8.dp)) {
                                    SearchField(ui, ui.query ?: lastQuery, model::search, "Tìm trong ${activeTab.label}",
                                        autoFocus = ui.query != null && screen == Screen.Home && ui.tab == activeTab)
                                }
                            }
                        }
                        when (activeTab) {
                            Tab.TODAY -> TodayTab(ui, page, model, todayList) { title, date ->
                                ScreenHeader(title, date)
                            }
                            Tab.DEADLINES -> DeadlinesTab(ui, page, model, dueList) { filter ->
                                Column {
                                    ScreenHeader(activeTab.label) {
                                        search()
                                        filter()
                                        HeaderAction("plus", "Thêm việc") { model.newTask() }
                                    }
                                    field()
                                }
                            }
                            Tab.CALENDAR -> CalendarTab(ui, page, model)
                            Tab.SUBJECTS -> SubjectsTab(ui, page, model) {
                                ScreenHeader(activeTab.label) { search() }
                                field()
                            }
                            Tab.NEWS -> NewsTab(ui, page, model, search, field)
                        }
                    }
                }
                Screen.Exams -> Column(inner) {
                    AnimatedVisibility(
                        visible = ui.query != null,
                        enter = expandSectionEnter(reduced),
                        exit = shrinkSectionExit(reduced),
                    ) {
                        Box(Modifier.padding(horizontal = Gutter, vertical = 8.dp)) {
                            SearchField(ui, ui.query ?: lastQuery, model::search, "Tìm trong Lịch thi",
                                autoFocus = ui.query != null && screen == Screen.Exams)
                        }
                    }
                    ExamsTab(ui, Modifier.fillMaxSize(), model)
                }
                is Screen.Article -> Article(ui.currentPost(currentScreen.post), ui, inner, model, missed)
                is Screen.Reader -> Reader(currentScreen.notice, ui, inner, model, missed)
                Screen.Notices -> NoticesScreen(ui, inner, model)
                Screen.Settings -> SettingsScreen(ui, inner, model)
                Screen.Alerts -> AlertsScreen(ui, inner, model)
                Screen.Accounts -> AccountsScreen(inner, model)
                Screen.Week -> WeekScreen(ui, inner, model)
                is Screen.Task -> TaskScreen(currentScreen.task, currentScreen.reminder, ui, inner, model)
                is Screen.Subject -> SubjectScreen(currentScreen.info, ui, inner, model)
                is Screen.Detail -> DetailScreen(
                    ui.agenda?.items?.firstOrNull { it.site == currentScreen.item.site && it.id == currentScreen.item.id } ?: currentScreen.item,
                    ui, inner, model,
                )
                is GuideScreen -> GuideContent(currentScreen, inner, model)
                is Screen.Login -> Unit
            }
        }
    }
}

/** Notices and settings, on all five tabs. */
@Composable
private fun HomeActions(ui: UiState, model: LumusModel) {
    val hasUnread = ui.inbox.items.any { it !in ui.inbox.read && it !in ui.deleting }
    HeaderAction("bell", if (hasUnread) "Thông báo, có tin chưa đọc" else "Thông báo", dot = hasUnread) { model.go(Screen.Notices) }
    val updates = (LocalContext.current.applicationContext as LumusApp).updates
    val available = !ui.sample && (updates.latest != null || updates.installState != InstallState.Idle)
    HeaderAction("gear", if (available) "Cài đặt, có bản cập nhật" else "Cài đặt", dot = available) { model.go(Screen.Settings) }
}

internal fun needsProgram(
    faculty: FacultyInfo?,
    faculties: List<FacultyInfo>,
    programs: List<uniffi.lumus_core.ProgramInfo>,
): Boolean = faculty != null && faculty.key == faculties.firstOrNull()?.key && programs.isNotEmpty()

@Composable
private fun StudyField(
    label: String,
    options: Map<String, String>,
    selected: String?,
    optional: Boolean = true,
    onPick: (String?) -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val value = options[selected]
    Group {
        GroupRow(
            value ?: label,
            onClick = { open = true },
            titleColor = if (value == null) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
            trailing = {
                Icon(icon("down"), null, Modifier.padding(end = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            },
        )
    }
    if (open) ChoiceSheet(label, { open = false }) {
        if (optional) item("none") { ChoiceRow("Chưa chọn", selected == null) { open = false; onPick(null) } }
        items(options.keys.toList(), key = { "option-$it" }) { key ->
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
    val singleMajor = chosen?.majors?.singleOrNull()?.name
    val effectiveMajor = singleMajor ?: major
    // Without a major, any program of the faculty is allowed, as on the desktop.
    val programs = chosen?.majors
        ?.filter { effectiveMajor == null || it.name == effectiveMajor }
        ?.flatMap { it.programs }
        ?.distinctBy { it.key }
        .orEmpty()
    val effectiveProgram = programs.singleOrNull()?.key ?: program
    val needProgram = needsProgram(chosen, faculties, programs)
    FadingColumn(modifier) {
        if (saved?.ready != true) {
            Muted(
                "Chọn khoa và chương trình để Lumus lấy đúng trang Courses, lịch thi và tin trường.",
                Modifier.padding(top = 4.dp),
            )
        }
        SectionHeader("Khoa")
        StudyField("Chọn khoa", faculties.associate { it.key to it.name }, faculty, optional = false) {
            if (faculty != it) {
                faculty = it
                val nextChosen = faculties.firstOrNull { f -> f.key == it }
                val nextMajor = nextChosen?.majors?.singleOrNull()?.name
                val nextPrograms = nextChosen?.majors
                    ?.filter { nextMajor == null || it.name == nextMajor }
                    ?.flatMap { it.programs }
                    ?.distinctBy { it.key }
                    .orEmpty()
                major = nextMajor
                program = nextPrograms.singleOrNull()?.key
            }
        }
        if (chosen != null && chosen.majors.isNotEmpty()) {
            if (chosen.majors.size == 1) {
                SectionHeader("Ngành")
                Group { GroupRow(chosen.majors.single().name) }
            } else {
                SectionHeader("Ngành (không bắt buộc)")
                StudyField("Chọn ngành", chosen.majors.associate { it.name to it.name }, effectiveMajor) { name ->
                    val next = chosen.majors.firstOrNull { it.name == name }
                    if (major != name) next?.preferredProgram?.let { program = it }
                    major = name
                    if (next != null && next.programs.none { it.key == program }) program = null
                    if (program == null) program = next?.programs?.singleOrNull()?.key
                }
            }
        }
        if (programs.isNotEmpty()) {
            if (programs.size == 1) {
                SectionHeader("Chương trình")
                Group { GroupRow(programs.single().name) }
            } else {
                SectionHeader(if (needProgram) "Chương trình" else "Chương trình (không bắt buộc)")
                StudyField(
                    "Chọn chương trình",
                    programs.associate { it.key to it.name },
                    effectiveProgram,
                    optional = !needProgram,
                ) { program = it }
                if (needProgram && effectiveProgram == null) {
                    Muted("Cần chọn để xác định trang Courses của bạn.", Modifier.padding(top = 6.dp), small = true)
                }
            }
        }
        LButton(
            "Lưu", { faculty?.let { onSave(it, effectiveMajor, effectiveProgram) } },
            Modifier.fillMaxWidth().padding(top = 24.dp),
            enabled = chosen != null && (!needProgram || effectiveProgram != null),
        )
    }
}

fun openLink(context: android.content.Context, url: String) {
    val uri = runCatching { Uri.parse(url) }.getOrNull() ?: return
    val scheme = uri.scheme?.lowercase() ?: return
    if (scheme !in setOf("http", "https", "mailto")) return
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, uri))
    } catch (_: Exception) {
    }
}

private fun noticeMenu(n: uniffi.lumus_core.NoticeInfo, ui: UiState, model: LumusModel, missed: () -> Unit): List<MenuAction> {
    val pinned = n in ui.inbox.pinned
    val read = n in ui.inbox.read
    return listOf(
        MenuAction(if (pinned) "Bỏ ghim" else "Ghim thông báo", "bookmark") {
            model.noticeAction(if (pinned) NoticeAction.Unpin else NoticeAction.Pin, n)
        },
        MenuAction(if (read) "Đánh dấu chưa đọc" else "Đánh dấu đã đọc", "done") {
            model.noticeAction(if (read) NoticeAction.Unread else NoticeAction.Read, n)
        },
        MenuAction("Lumus bỏ sót điều gì?", "message", missed),
        MenuAction("Xoá thông báo", "trash") { model.deleteNotice(n) },
    )
}

@Composable
fun NoticesScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val inbox = ui.inbox
    var kind by rememberSaveable { mutableStateOf<String?>(null) }
    var filtering by remember { mutableStateOf(false) }
    val all = shownNotices(inbox.items, ui.deleting)
    if (all.isEmpty() && ui.correction == null) {
        val noSource = !ui.hasDeadlineSource && !ui.hasTimetable
        Column(modifier.page().verticalScroll(rememberScrollState())) {
            ScreenHeader("Thông báo")
            Empty(if (noSource) "Chưa có dữ liệu thông báo." else "Chưa có thông báo nào.")
            if (noSource) Column(Modifier.padding(horizontal = Edge)) { SignInLines(ui, model) { null } }
        }
        return
    }
    val shown = shownNotices(all, emptySet(), kind)
    val unreadCount = all.count { it !in inbox.read }
    FadingList(modifier.page(), contentPadding = PaddingValues(bottom = 32.dp)) {
        item("tools") {
            ScreenHeader("Thông báo") {
                if (unreadCount > 0) HeaderAction("done", "Đánh dấu đã đọc, $unreadCount chưa đọc") {
                    model.noticeAction(NoticeAction.ReadAll)
                }
                OverflowMenu(listOf(MenuAction("Lọc", "filter") { filtering = true }))
            }
        }
        ui.correction?.let { item("correction") { AfterCorrection(it, model) } }
        kind?.let { on -> item(key = "chips") { FilterChips(listOf(on)) { kind = null } } }
        if (shown.isEmpty()) item(key = "none") { Muted("Không còn thông báo loại này.", Modifier.padding(Edge)) }
        itemsIndexed(shown, key = { _, notice -> noticeKey(notice) }) { i, n ->
            val date = dayOf(n.at)
            if (i == 0 || date != dayOf(shown[i - 1].at)) {
                val today = dayOf(now())
                Spacer(Modifier.height(16.dp))
                SectionLine(when (date) {
                    today -> "Hôm nay"
                    today.minusDays(1) -> "Hôm qua"
                    else -> longDay(date)
                })
            }
            var missed by rememberSaveable { mutableStateOf(false) }
            NoticeRow(n, ui.twoCampuses, n !in inbox.read, n in inbox.pinned, inbox.groups[n], noticeMenu(n, ui, model) { missed = true }) { model.readNotice(n) }
            if (missed) InlineReport(n.missed(), Modifier.padding(horizontal = Edge), "Lumus bỏ sót điều gì?", opened = true)
        }
    }
    if (filtering) ChoiceSheet("Lọc", { filtering = false }) {
        item("all") { ChoiceRow("Tất cả loại", kind == null) { kind = null; filtering = false } }
        items(all.map { it.kind }.distinct(), key = { "kind-$it" }) { option ->
            ChoiceRow(option, kind == option) { kind = option; filtering = false }
        }
    }
}

/** A body whose first line only says the title again starts after it. */
internal fun withoutRepeat(title: String, text: String): String =
    if (text.substringBefore('\n').trim() == title.trim()) text.substringAfter('\n', "").trimStart('\n') else text

@Composable
private fun Reader(n: uniffi.lumus_core.NoticeInfo, ui: UiState, modifier: Modifier, model: LumusModel, missed: Boolean) {
    val context = LocalContext.current
    val group = ui.inbox.groups[n]
    val source = (n.link.startsWith("https://") || n.link.startsWith("http://")) && hasDirectLink(n.link)
    // 8dp within the heading, 16dp before the body, 24dp before the buttons.
    FadingList(modifier, contentPadding = PaddingValues(start = Edge, end = Edge, top = 8.dp, bottom = 32.dp)) {
        val body = scheduleText(n.body, ui.twoCampuses)
        val heading = noticeHeading(n.kind, body).second
        item("title") {
            Text(wide(heading, -.03f), style = lumusStyle(28f, 1.24f, -.03f, FontWeight.SemiBold))
            Muted(if (n.schoolDate() != null) n.kind else "${n.kind}, ${dueText(n.at)}", Modifier.padding(top = 8.dp))
        }
        if (missed) item("missed") { InlineReport(n.missed(), label = "Lumus bỏ sót điều gì?", opened = true) }
        val rest = withoutRepeat(heading, body.substringAfter('\n', ""))
        if (rest.isNotBlank()) item("rest") { Text(rest, Modifier.padding(top = 16.dp)) }
        if (group != null) item("notice-group") {
            var due by remember(group.version) { mutableStateOf(group.due) }
            Column(Modifier.padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (group.quote.isNotBlank()) Text(group.quote.trim())
                if (group.due.isNotBlank()) {
                    val previous = group.before.takeIf { it.isNotEmpty() }?.let { "$it → " }.orEmpty()
                    Text("Hạn $previous${group.due}", fontWeight = FontWeight.SemiBold, color = lumus.ink)
                }
                if (group.quote.isNotBlank()) InlineReport(group.correction())
                if (group.members.size > 1 || group.sources.size > 1) {
                    Muted("Gộp từ ${group.sources.size.coerceAtLeast(group.members.size)} nguồn")
                    InlineReport(group.correction(true))
                }
                group.sources.filter { it.url != n.link && it.url.startsWith("https://") }.forEach { other ->
                    LButton("Mở ${other.name}", { openLink(context, other.url) }, kind = Kind.Quiet)
                }
                // The first decision is the page's one solid button.
                group.actions.forEachIndexed { i, choice ->
                    if (choice.action == "edit") {
                        // A notice naming only a day: the date is filled in, the hour is the student's.
                        if (group.due.isNotEmpty() && ':' !in group.due) DateTimeRow { part ->
                            val time = due.substringBefore(' ', "")
                            val date = due.substringAfter(' ')
                            DigitField(
                                time, { due = timeText(it) + " " + date }, 4, ::timeText,
                                part(2f), label = "Giờ", placeholder = "hh:mm",
                            )
                            DigitField(
                                date, { due = "$time " + dateText(it) }, 8, ::dateText,
                                part(3f), label = "Ngày", placeholder = "dd/mm/yyyy",
                            )
                        } else DigitField(due, { due = examMask(it) }, 12, ::examMask, Modifier.fillMaxWidth(), timeFirst = true, label = "Hạn mới", placeholder = "hh:mm dd/mm/yyyy")
                    }
                    LButton(choice.label.replace(" · ", ", "), { model.decideNotice(group, choice, due) }, Modifier.fillMaxWidth(), kind = if (i == 0) Kind.Primary else Kind.Tint)
                }
            }
        }
        val content = if (n.content != n.body) withoutRepeat(heading, n.content) else ""
        if (content.isNotBlank() && content.trim() != rest.trim() && content.trim() != group?.quote?.trim()) {
            item("content") {
                Box(Modifier.padding(top = 16.dp)) { ArticleText(content, n.anchors) }
            }
        }
        if (n.kind == "Tài liệu mới") item("course") {
            LButton(
                "Mở môn học",
                { model.openCourse(n.link) { openLink(context, it) } },
                Modifier.fillMaxWidth().padding(top = 24.dp),
                kind = Kind.Primary,
            )
        } else if (source) item("source") {
            LButton(
                if (n.link.startsWith("https://classroom.google.com/")) "Mở trên Classroom" else "Mở nguồn",
                { openLink(context, n.link) },
                Modifier.fillMaxWidth().padding(top = 24.dp),
                kind = if (group?.actions.isNullOrEmpty()) Kind.Primary else Kind.Tint,
                leading = icon("open"),
            )
        }
        if (n.content.isNotBlank() && ("diễn đàn" in n.kind || n.kind == "Tin trường")) {
            item("analyze") {
                LButton("Quét thông báo", {
                    val scan = Screen.Assistant(initial = (n.body + "\n" + n.content).take(16000))
                    val posted = n.analysisDate()
                    scan.posted.value = displayDate(posted?.toString().orEmpty())
                    model.go(scan)
                }, Modifier.fillMaxWidth().padding(top = if (source) 8.dp else 24.dp), kind = Kind.Quiet)
            }
        }
    }
}

internal fun siteStatusSubtitle(signedIn: Boolean, enabled: Boolean, connecting: Boolean): String = when {
    connecting -> "Đang kết nối và đồng bộ ở nền…"
    !enabled && signedIn -> "Đã tắt đồng bộ · Giữ phiên"
    !enabled -> "Đã tắt đồng bộ"
    signedIn -> "Đang đồng bộ"
    else -> "Chưa đăng nhập"
}

@OptIn(ExperimentalMaterial3Api::class)
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun LoginScreen(site: SiteInfo, request: LoginRequest, onBack: () -> Unit, onToken: (String) -> Unit) {
    var done by remember { mutableStateOf(false) }
    var offline by remember { mutableStateOf(false) }
    Scaffold(
        topBar = {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
                title = { Text("Courses ${site.name}") },
                navigationIcon = { IconButton(onClick = onBack) { Icon(icon("close"), "Huỷ đăng nhập") } },
            )
        },
    ) { padding ->
        if (offline) {
            Column(Modifier.padding(padding).padding(Edge)) {
                Text("Không mở được trang đăng nhập. Kiểm tra kết nối mạng rồi thử lại.")
                LButton("Thử lại", { offline = false }, kind = Kind.Quiet)
            }
        } else AndroidView(
            modifier = Modifier.padding(padding).fillMaxSize(),
            factory = { context ->
                WebView(context).apply {
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    settings.allowFileAccess = false
                    settings.allowContentAccess = false
                    webViewClient = object : WebViewClient() {
                        override fun onReceivedError(view: WebView, req: WebResourceRequest, error: android.webkit.WebResourceError) {
                            if (req.isForMainFrame && !done) offline = true
                        }

                        // Moodle hands the token back as a link to <scheme>://token=…, caught here
                        // so no other app on the phone (such as the Moodle app) receives it.
                        override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean {
                            val url = req.url.toString()
                            if (req.isForMainFrame && url.startsWith(request.scheme + "://")) {
                                if (!done) {
                                    done = true
                                    onToken(url)
                                }
                                return true
                            }
                            return !url.startsWith("https://")
                        }
                    }
                    done = false
                    loadUrl(request.url)
                }
            },
            onRelease = { view ->
                done = true
                view.stopLoading()
                view.destroy()
            },
        )
    }
}

