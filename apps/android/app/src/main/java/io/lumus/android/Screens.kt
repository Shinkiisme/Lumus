package io.lumus.android

import android.Manifest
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LumusScreen(model: LumusModel, launchedFromLink: Boolean = false, onClose: () -> Unit) {
    val ui by model.ui.collectAsStateWithLifecycle()
    val app = LocalContext.current.applicationContext as LumusApp
    val reduced = LocalReducedMotion.current
    var splashDismissed by rememberSaveable { mutableStateOf(launchedFromLink || reduced) }
    var contentMounted by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(ui.bootReady, ui.screen) {
        if (ui.bootReady && ui.screen == GuideScreen.Intro) {
            splashDismissed = true
            contentMounted = true
        }
    }
    val showSplash = !splashDismissed && !reduced && (app.introSeen || (ui.bootReady && ui.screen != GuideScreen.Intro))
    val awaitingFirstIntro = !splashDismissed && !ui.bootReady && !app.introSeen
    val shouldMountContent = !awaitingFirstIntro && (!showSplash || contentMounted)
    val interceptBack = ui.tour != null ||
        ui.portalPhase == PortalPhase.Login ||
        ((ui.screen == Screen.Home || ui.screen == Screen.Exams) && ui.query != null) ||
        ui.canGoBack ||
        (ui.sample && ui.screen == Screen.Home)
    BackHandler(enabled = interceptBack && !showSplash) {
        when {
            ui.tour != null -> model.endTour()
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
            CompositionLocalProvider(LocalClassroom provides ui.classroom) { AppContent(ui, model) }
            ui.submit?.let { SubmitSheet(it, model) }
            if (ui.portalPhase == PortalPhase.Login || ui.portalPhase == PortalPhase.Reading) {
                PortalScreen(model, ui.portalPhase == PortalPhase.Reading)
            }
            ui.tour?.let { TourOverlay(it, ui, model) }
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
    // The day picked on Hôm nay's week strip, as an epoch day; null is today.
    var pickedDay by rememberSaveable { mutableStateOf<Long?>(null) }
    val snackbar = remember { SnackbarHostState() }
    val reduced = LocalReducedMotion.current
    LaunchedEffect(ui.undo) {
        ui.undo?.let {
            val result = snackbar.showSnackbar(it.text, "Hoàn tác", duration = SnackbarDuration.Long)
            model.settleUndo(it, result == SnackbarResult.ActionPerformed)
        }
    }
    LaunchedEffect(ui.message) {
        ui.message?.let {
            snackbar.showSnackbar(it)
            model.dismissMessage()
        }
    }

    LaunchedEffect(ui.incoming, ui.screen, ui.bootReady, ui.submit, ui.tour, ui.portalPhase) {
        if (ui.incoming != null && ui.bootReady && ui.screen == Screen.Home &&
            ui.submit == null && ui.tour == null && ui.portalPhase == PortalPhase.Idle) model.openIncoming()
    }
    val screen = ui.screen
    if (screen is Screen.Login) {
        LoginScreen(screen.site, screen.request, onBack = { model.goBack() }) { uri ->
            model.finishLogin(screen.site, screen.request, uri)
        }
        return
    }
    if (screen == Screen.Home) {
        AskForNotifications()
        val updates = (LocalContext.current.applicationContext as LumusApp).updates
        LaunchedEffect(ui.sample) { if (!ui.sample) updates.auto() }
    }
    var lastQuery by remember { mutableStateOf("") }
    if (ui.query != null) lastQuery = ui.query
    val (title, actions) = when (screen) {
        is Screen.ScanReview -> "Kết quả quét" to false
        is Screen.Assistant -> (if (screen.ask) "Hỏi Lumus" else "Quét") to false
        Screen.Home -> ui.tab.label to true
        Screen.Setup -> "Hồ sơ học tập" to false
        is Screen.Reader -> "Chi tiết thông báo" to false
        Screen.Notices -> "Thông báo" to false
        Screen.Settings -> "Cài đặt" to false
        Screen.Alerts -> "Cài đặt thông báo" to false
        Screen.Accounts -> "Tài khoản và dữ liệu" to false
        Screen.Week -> "Lịch" to false
        Screen.Exams -> "Lịch thi" to false
        is Screen.Detail -> "Chi tiết" to false
        is Screen.Task -> (if (screen.task.id == 0uL) "Thêm việc" else "Việc cá nhân") to false
        is Screen.Subject -> "Môn học" to false
        is Screen.Login -> "" to false
        is GuideScreen -> guideTitle(screen) to false
    }
    val keyboardOpen = WindowInsets.isImeVisible
    val todayList = rememberLazyListState()
    val dueList = rememberLazyListState()
    var filtering by rememberSaveable { mutableStateOf(false) }
    val onToday = screen == Screen.Home && ui.tab == Tab.TODAY
    val today = dayOf(now())
    val date = shownDay(pickedDay, today)
    // The list the Thêm việc button floats over; it shrinks to its icon once that list has scrolled.
    val addList = when {
        screen != Screen.Home || keyboardOpen -> null
        ui.tab == Tab.TODAY -> todayList
        ui.tab == Tab.DEADLINES -> dueList
        else -> null
    }
    val addExpanded by remember(addList) {
        derivedStateOf { addList == null || addList.firstVisibleItemIndex == 0 && addList.firstVisibleItemScrollOffset == 0 }
    }
    BackHandler(enabled = onToday && date != today && ui.query == null && ui.tour == null) { pickedDay = null }
    Scaffold(
        topBar = {
            Column {
            TopAppBar(
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
                title = {
                    AnimatedContent(
                        targetState = (if (onToday) day(date) else title) to actions,
                        transitionSpec = {
                            fadeIn(tween(fadeDuration(Motion.FastMs, reduced))) togetherWith
                                fadeOut(tween(fadeDuration(110, reduced)))
                        },
                        label = "topBarTitle",
                    ) { (text, isHome) ->
                        val style = if (isHome) MaterialTheme.typography.headlineMedium else MaterialTheme.typography.titleLarge
                        // Shrinks before it would cut the date off.
                        Text(
                            text,
                            if (isHome) Modifier.padding(start = 4.dp) else Modifier,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            autoSize = TextAutoSize.StepBased(minFontSize = 16.sp, maxFontSize = style.fontSize),
                            style = style.copy(lineHeight = TextUnit.Unspecified),
                        )
                    }
                },
                navigationIcon = {
                    if (screen != Screen.Home && !((screen == Screen.Setup || screen == GuideScreen.Intro) && ui.studies?.ready != true)) {
                        IconButton(onClick = { model.goBack() }) { Icon(icon("left"), "Quay lại") }
                    }
                },
                actions = {
                    val searches = screen == Screen.Exams ||
                        actions && (ui.tab == Tab.DEADLINES || ui.tab == Tab.SUBJECTS || ui.tab == Tab.NEWS)
                    if (searches) {
                        IconButton(onClick = { model.search(if (ui.query == null) "" else null) }) {
                            if (ui.query == null) Icon(icon("search"), "Tìm kiếm")
                            else Icon(icon("close"), "Đóng tìm kiếm")
                        }
                    } else if (actions) {
                        IconButton(onClick = { model.go(Screen.Assistant(ask = true)) }) {
                            Icon(icon("search"), "Tìm hoặc hỏi Lumus")
                        }
                    }
                    if (screen == Screen.Exams) {
                        val context = LocalContext.current
                        OverflowMenu(
                            listOfNotNull(
                                MenuAction("Kế hoạch năm học", "file") { model.schoolDocument(false) { openFile(context, it, model::notify) } },
                                ui.exams?.let { book -> MenuAction("Xem lịch thi gốc", "open") { openLink(context, book.source) } },
                            ),
                        )
                    }
                    if (actions && ui.tab == Tab.DEADLINES) {
                        IconButton(onClick = { filtering = true }) { Icon(icon("filter"), "Lọc") }
                    } else if (actions) {
                        val hasUnread = ui.inbox.items.any { it !in ui.inbox.read && it !in ui.deleting }
                        IconButton(onClick = { model.go(Screen.Notices) }, Modifier.tourSpot(TourSpot.BELL)) {
                            BadgedBox(badge = { if (hasUnread) Badge(containerColor = MaterialTheme.colorScheme.primary) }) {
                                Icon(icon("bell"), if (hasUnread) "Thông báo, có tin chưa đọc" else "Thông báo")
                            }
                        }
                        IconButton(onClick = { model.go(Screen.Settings) }, Modifier.tourSpot(TourSpot.GEAR)) {
                            val updates = (LocalContext.current.applicationContext as LumusApp).updates
                            val available = !ui.sample && (updates.latest != null || updates.installState != InstallState.Idle)
                            BadgedBox(badge = { if (available) Badge(containerColor = MaterialTheme.colorScheme.primary) }) {
                                Icon(icon("gear"), if (available) "Cài đặt, có bản cập nhật" else "Cài đặt")
                            }
                        }
                    }
                    Spacer(Modifier.width(4.dp))
                },
            )
            AnimatedVisibility(
                visible = ui.sample,
                enter = expandSectionEnter(reduced),
                exit = shrinkSectionExit(reduced),
            ) {
                SampleBar(model)
            }
            }
        },
        bottomBar = {
            AnimatedVisibility(
                visible = screen == Screen.Home && !keyboardOpen,
                enter = if (reduced) fadeIn(tween(fadeDuration(120, true)))
                else slideInVertically(tween(Motion.MediumMs, easing = Motion.EmphasizedDecelerate)) { it / 2 } + fadeIn(tween(Motion.FastMs)),
                exit = if (reduced) fadeOut(tween(fadeDuration(100, true)))
                else slideOutVertically(tween(Motion.ExitMs, easing = Motion.EmphasizedAccelerate)) { it / 2 } + fadeOut(tween(120)),
            ) {
                BottomBar(ui.tab) { tab ->
                    // Hôm nay tapped again goes back to today.
                    if (tab == Tab.TODAY && ui.tab == Tab.TODAY) pickedDay = null
                    model.selectTab(tab)
                }
            }
        },
        floatingActionButton = {
            // With large text the label would cover too much of the page.
            val labelled = addExpanded && LocalDensity.current.fontScale < 1.5f
            if (addList != null) ExtendedFloatingActionButton(
                onClick = { model.newTask() },
                expanded = labelled,
                icon = { Icon(icon("plus"), if (labelled) null else "Thêm việc") },
                text = { Text("Thêm việc") },
                containerColor = MaterialTheme.colorScheme.primaryContainer,
                contentColor = MaterialTheme.colorScheme.primary,
                elevation = FloatingActionButtonDefaults.elevation(defaultElevation = 2.dp, pressedElevation = 2.dp),
            )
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
                Screen.Setup -> SetupScreen(ui.faculties, ui.studies, inner, model::saveChoice)
                Screen.Home -> {
                    Column(inner) {
                        AnimatedVisibility(
                            visible = ui.query != null,
                            enter = expandSectionEnter(reduced),
                            exit = shrinkSectionExit(reduced),
                        ) {
                            Box(Modifier.padding(horizontal = Gutter, vertical = 8.dp)) {
                                SearchField(ui.query ?: lastQuery, model::search, "Tìm trong ${ui.tab.label}", autoFocus = ui.query != null)
                            }
                        }
                        AnimatedContent(
                            targetState = ui.tab,
                            modifier = Modifier.fillMaxSize(),
                            transitionSpec = { directionalSlideTransition(tabDirection(initialState, targetState), reduced, 0.06f, 180) },
                            label = "homeTab",
                        ) { activeTab ->
                            val page = Modifier.fillMaxSize()
                            when (activeTab) {
                                Tab.TODAY -> TodayTab(ui, page, model, todayList, pickedDay) { pickedDay = it }
                                Tab.DEADLINES -> DeadlinesTab(ui, page, model, dueList, filtering) { filtering = false }
                                Tab.CALENDAR -> CalendarTab(ui, page, model)
                                Tab.SUBJECTS -> SubjectsTab(ui, page, model)
                                Tab.NEWS -> NewsTab(ui, page, model)
                            }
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
                            SearchField(ui.query ?: lastQuery, model::search, "Tìm trong Lịch thi", autoFocus = ui.query != null)
                        }
                    }
                    ExamsTab(ui, Modifier.fillMaxSize(), model)
                }
                is Screen.Reader -> Reader(currentScreen.notice, ui, inner, model)
                Screen.Notices -> NoticesScreen(ui, inner, model)
                Screen.Settings -> SettingsScreen(ui, inner, model)
                Screen.Alerts -> AlertsScreen(ui, inner, model)
                Screen.Accounts -> AccountsScreen(inner, model)
                Screen.Week -> WeekScreen(ui, inner, model)
                is Screen.Task -> TaskScreen(currentScreen.task, currentScreen.reminder, ui, inner, model)
                is Screen.Subject -> SubjectScreen(currentScreen.info, ui, inner, model)
                is Screen.Detail -> DetailScreen(
                    ui.agenda?.items?.firstOrNull { it.site == currentScreen.item.site && it.id == currentScreen.item.id } ?: currentScreen.item,
                    inner, model,
                )
                is GuideScreen -> GuideContent(currentScreen, inner, model)
                is Screen.Login -> Unit
            }
        }
    }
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
    val uri = runCatching { Uri.parse(url) }.getOrNull() ?: return
    val scheme = uri.scheme?.lowercase() ?: return
    if (scheme !in setOf("http", "https", "mailto")) return
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, uri))
    } catch (_: Exception) {
    }
}

@Composable
private fun ArticleText(content: String, anchors: String?) {
    val context = LocalContext.current
    val color = MaterialTheme.colorScheme.primary
    val parts = remember(content, anchors) { uniffi.lumus_core.articleParts(content, anchors) }
    val text = remember(parts, color, context) {
        val styles = TextLinkStyles(style = SpanStyle(color = color, textDecoration = TextDecoration.Underline))
        buildAnnotatedString {
            for (part in parts) {
                val url = part.url
                if (url == null) append(part.text)
                else withLink(LinkAnnotation.Url(url, styles) { openLink(context, url) }) {
                    append(part.text)
                }
            }
        }
    }
    androidx.compose.foundation.text.selection.SelectionContainer {
        Text(text, style = MaterialTheme.typography.bodyLarge)
    }
}

@Composable
fun DetailScreen(d: Deadline, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val now = now()
    val colors = MaterialTheme.colorScheme
    FadingColumn(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(d.title, style = MaterialTheme.typography.headlineSmall)
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            // Colour only while the time still asks for something.
            val open = d.status != DeadlineStatus.SUBMITTED
            Text(
                "${if (d.quiz) "Đóng bài" else "Hạn nộp"} ${dueText(d.due)}",
                style = MaterialTheme.typography.titleMedium,
                color = when {
                    open && d.due <= now -> colors.error
                    open && studyDay(d.due) == dayOf(now) -> lumus.deadline
                    else -> colors.onSurface
                },
            )
            nightNote(d.due)?.let { Muted(it) }
            if (d.course.isNotBlank()) Muted(d.course)
            Muted(statusLine(d, LocalClassroom.current))
        }
        if (canSubmit(d.site, d.quiz)) Requirements(d, model.ui.value.sample)
        SubmitEntry(d, model, primary = true)
        if (hasDirectLink(d.page)) {
            LButton(
                if (d.site == CLASSROOM) "Mở trên Classroom" else "Mở trên Courses",
                { openLink(context, d.page) }, Modifier.fillMaxWidth(),
                kind = if (canSubmit(d.site, d.quiz)) Kind.Tint else Kind.Primary, leading = icon("open"),
            )
        }
        val description = remember(d) { detailDescription(d) }
        if (description.isNotBlank()) {
            ArticleText(description, d.anchors)
        }
        if (d.links.isNotEmpty()) Column {
            Hairline()
            Text("Tệp và liên kết", Modifier.padding(top = 12.dp), style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
            for (link in d.links) LinkRow(link.name, Uri.parse(link.url).host) { openLink(context, link.url) }
        }
    }
}

/** A link as a line of the page, flush with the text above it. */
@Composable
private fun LinkRow(name: String, note: String?, open: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = open).heightIn(min = 52.dp).padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(name, color = MaterialTheme.colorScheme.primary)
            if (!note.isNullOrEmpty()) Muted(note)
        }
        Icon(icon("open"), null, Modifier.padding(start = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

private fun noticeMenu(n: uniffi.lumus_core.NoticeInfo, ui: UiState, model: LumusModel): List<MenuAction> {
    val pinned = n in ui.inbox.pinned
    val read = n in ui.inbox.read
    return listOf(
        MenuAction(if (pinned) "Bỏ ghim" else "Ghim thông báo", "bookmark") {
            model.noticeAction(if (pinned) NoticeAction.Unpin else NoticeAction.Pin, n)
        },
        MenuAction(if (read) "Đánh dấu chưa đọc" else "Đánh dấu đã đọc", "done") {
            model.noticeAction(if (read) NoticeAction.Unread else NoticeAction.Read, n)
        },
        MenuAction("Xoá thông báo", "trash") { model.deleteNotice(n) },
    )
}

@Composable
fun NoticesScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val inbox = ui.inbox
    var kind by rememberSaveable { mutableStateOf<String?>(null) }
    var filtering by remember { mutableStateOf(false) }
    val all = shownNotices(inbox.items, ui.deleting)
    if (all.isEmpty()) {
        val noSource = !ui.hasDeadlineSource && !ui.hasTimetable
        Column(modifier) {
            Empty("bell", if (noSource) "Chưa có dữ liệu thông báo." else "Chưa có thông báo nào.")
            if (noSource) Column(Modifier.padding(horizontal = Edge)) { SignInLines(ui, model) { null } }
        }
        return
    }
    val shown = shownNotices(all, emptySet(), kind)
    val unreadCount = all.count { it !in inbox.read }
    FadingList(modifier.page(), contentPadding = PaddingValues(bottom = 32.dp)) {
        item(key = "tools") {
            Row(
                Modifier.fillMaxWidth().padding(start = Edge, end = 8.dp, top = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Muted(if (unreadCount > 0) "$unreadCount chưa đọc" else "", Modifier.weight(1f))
                if (unreadCount > 0) TextButton({ model.noticeAction(NoticeAction.ReadAll) }) { Text("Đánh dấu đã đọc") }
                IconButton({ filtering = true }) {
                    Icon(icon("filter"), "Lọc", tint = if (kind != null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
        kind?.let { on -> item(key = "chips") { FilterChips(listOf(on)) { kind = null } } }
        if (shown.isEmpty()) item(key = "none") { Muted("Không còn thông báo loại này.", Modifier.padding(Edge)) }
        itemsIndexed(shown, key = { _, notice -> noticeKey(notice) }) { _, n ->
            Hairline(Modifier.padding(horizontal = Edge))
            NoticeRow(n, n !in inbox.read, n in inbox.pinned, inbox.groups[n], noticeMenu(n, ui, model)) { model.readNotice(n) }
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
private fun Reader(n: uniffi.lumus_core.NoticeInfo, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    val group = ui.inbox.groups[n]
    val source = (n.link.startsWith("https://") || n.link.startsWith("http://")) && hasDirectLink(n.link)
    // 8dp within the heading, 16dp before the body, 24dp before the buttons.
    FadingList(modifier, contentPadding = pagePadding()) {
        val heading = noticeHeading(n.kind, n.body).second
        item("title") {
            Row {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(heading, style = MaterialTheme.typography.titleLarge)
                    Muted(if (n.schoolDate() != null) n.kind else "${n.kind}, ${dueText(n.at)}")
                }
                OverflowMenu(noticeMenu(n, ui, model))
            }
        }
        val rest = withoutRepeat(heading, n.body.substringAfter('\n', ""))
        if (rest.isNotBlank()) item("rest") { Text(rest, Modifier.padding(top = 16.dp)) }
        if (group != null) item("notice-group") {
            var due by remember(group.version) { mutableStateOf(group.due) }
            Column(Modifier.padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (group.quote.isNotBlank()) Text(group.quote.trim())
                if (group.due.isNotBlank()) {
                    val previous = group.before.takeIf { it.isNotEmpty() }?.let { "$it → " }.orEmpty()
                    Text("Hạn $previous${group.due}", fontWeight = FontWeight.SemiBold, color = lumus.deadline)
                }
                group.sources.filter { it.url != n.link && it.url.startsWith("https://") }.forEach { other ->
                    LButton("Mở ${other.name}", { openLink(context, other.url) }, kind = Kind.Quiet)
                }
                // The first decision is the page's one solid button.
                group.actions.forEachIndexed { i, choice ->
                    if (choice.action == "edit") {
                        LumusTextField(due, { due = it }, Modifier.fillMaxWidth(), label = "Hạn mới", placeholder = "hh:mm dd/mm/yyyy", singleLine = true)
                    }
                    LButton(choice.label, { model.decideNotice(group, choice, due) }, Modifier.fillMaxWidth(), kind = if (i == 0) Kind.Primary else Kind.Tint)
                }
            }
        }
        val content = if (n.content != n.body) withoutRepeat(heading, n.content) else ""
        if (content.isNotBlank() && content.trim() != rest.trim()) {
            item("content") {
                Box(Modifier.padding(top = 16.dp)) { ArticleText(content, n.anchors) }
            }
        }
        if (source) item("source") {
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

@Composable
fun SettingsScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val faculty = ui.faculties.firstOrNull { it.key == ui.studies?.faculty }
    val program = faculty?.majors?.flatMap { it.programs }?.firstOrNull { it.key == ui.studies?.program }
    val portal = ui.portal?.takeIf { it.fetched > 0 }
    val major = ui.studies?.major?.takeUnless { it.equals(faculty?.name, ignoreCase = true) }
    FadingColumn(modifier) {
        if (!ui.sample) UpdateSettings()
        SectionHeader("Hồ sơ học tập")
        Group(Modifier.tourSpot(TourSpot.PROFILE)) {
            GroupRow(
                faculty?.name ?: "Chọn khoa",
                listOfNotNull(major, program?.name).joinToString(", "),
                onClick = { model.go(Screen.Setup) }, leading = { Icon(icon("cap"), null) }, chevron = true,
            )
        }
        SyncSettingsSection(ui, model, Modifier.tourSpot(TourSpot.SYNC))
        SectionHeader("Tuỳ chọn")
        Group {
            val app = LocalContext.current.applicationContext as LumusApp
            var themeOpen by remember { mutableStateOf(false) }
            GroupRow("Giao diện", onClick = { themeOpen = true }, leading = { Icon(icon("moon"), null) }) {
                Muted(app.themeMode.label)
                Spacer(Modifier.width(4.dp))
                Icon(icon("down"), null, Modifier.padding(end = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (themeOpen) ChoiceSheet("Giao diện", { themeOpen = false }) {
                items(ThemeMode.entries, key = { it.name }) { mode ->
                    ChoiceRow(mode.label, app.themeMode == mode) {
                        themeOpen = false
                        app.selectTheme(mode)
                    }
                }
            }
            Hairline(start = Gutter)
            var scaleOpen by remember { mutableStateOf(false) }
            GroupRow("Cỡ chữ", onClick = { scaleOpen = true }, leading = { Icon(icon("type"), null) }) {
                Muted("${app.textScale.label} (${app.textScale.detail})")
                Spacer(Modifier.width(4.dp))
                Icon(icon("down"), null, Modifier.padding(end = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (scaleOpen) ChoiceSheet("Cỡ chữ", { scaleOpen = false }) {
                items(TextScale.entries, key = { it.name }) { scale ->
                    ChoiceRow("${scale.label} (${scale.detail})", app.textScale == scale) {
                        scaleOpen = false
                        app.selectTextScale(scale)
                    }
                }
            }
            Hairline(start = Gutter)
            Box(Modifier.tourSpot(TourSpot.ALERTS)) {
                GroupRow(
                    "Thông báo", "Mốc nhắc và giờ yên lặng",
                    onClick = { model.go(Screen.Alerts) }, leading = { Icon(icon("bell"), null) }, chevron = true,
                )
            }
            if (!ui.sample) {
                Hairline(start = Gutter)
                AccountsEntryRow(model)
                Hairline(start = Gutter)
                FeedbackRow { model.notify("Đã gửi góp ý. Cảm ơn bạn!") }
            }
        }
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
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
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
                    settings.allowFileAccess = false
                    settings.allowContentAccess = false
                    webViewClient = object : WebViewClient() {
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

