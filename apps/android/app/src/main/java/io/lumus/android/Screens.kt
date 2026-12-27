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
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalView
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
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
import androidx.compose.ui.text.style.TextAlign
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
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
import androidx.compose.ui.text.style.TextOverflow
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
        (ui.screen == Screen.Home && ui.query != null) ||
        ui.canGoBack ||
        (ui.sample && ui.screen == Screen.Home)
    BackHandler(enabled = interceptBack && !showSplash) {
        when {
            ui.tour != null -> model.endTour()
            ui.portalPhase == PortalPhase.Login -> model.closePortal()
            ui.screen == Screen.Home && ui.query != null -> model.search(null)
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
    val snackbar = remember { SnackbarHostState() }
    val reduced = LocalReducedMotion.current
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
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
                title = {
                    AnimatedContent(
                        targetState = title to actions,
                        transitionSpec = {
                            fadeIn(tween(fadeDuration(Motion.FastMs, reduced))) togetherWith
                                fadeOut(tween(fadeDuration(110, reduced)))
                        },
                        label = "topBarTitle",
                    ) { (text, isHome) ->
                        Text(
                            text,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            style = if (isHome) MaterialTheme.typography.headlineSmall else MaterialTheme.typography.titleLarge,
                        )
                    }
                },
                navigationIcon = {
                    if (screen != Screen.Home && !((screen == Screen.Setup || screen == GuideScreen.Intro) && ui.studies?.ready != true)) {
                        IconButton(onClick = { model.goBack() }) { Icon(icon("left"), "Quay lại") }
                    }
                },
                actions = {
                    if (actions) {
                        if (ui.tab == Tab.TODAY) {
                            IconButton(onClick = { model.go(Screen.Assistant(ask = true)) }) {
                                Icon(icon("assistant"), "Hỏi Lumus và quét thông báo", tint = MaterialTheme.colorScheme.primary)
                            }
                        } else if (ui.tab != Tab.NEWS) {
                            IconButton(onClick = { model.search(if (ui.query == null) "" else null) }) {
                                if (ui.query == null) Icon(icon("search"), "Tìm kiếm")
                                else Icon(icon("close"), "Đóng tìm kiếm")
                            }
                        }
                        if (ui.tab == Tab.TODAY || ui.tab == Tab.DEADLINES) {
                            FilledTonalIconButton(
                                onClick = { model.newTask() },
                                colors = IconButtonDefaults.filledTonalIconButtonColors(
                                    containerColor = MaterialTheme.colorScheme.primaryContainer,
                                    contentColor = MaterialTheme.colorScheme.primary,
                                ),
                            ) { Icon(icon("plus"), "Thêm việc") }
                        }
                        val hasUnread = ui.inbox.items.any { it !in ui.inbox.read }
                        IconButton(onClick = { model.go(Screen.Notices) }, Modifier.tourSpot(TourSpot.BELL)) {
                            BadgedBox(badge = { if (hasUnread) Badge(containerColor = MaterialTheme.colorScheme.primary) }) {
                                Icon(icon("bell"), "Thông báo")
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
                TabCapsule(ui.tab, model::selectTab)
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
                                Tab.TODAY -> TodayTab(ui, page, model)
                                Tab.DEADLINES -> DeadlinesTab(ui, page, model)
                                Tab.SUBJECTS -> SubjectsTab(ui, page, model)
                                Tab.EXAMS -> ExamsTab(ui, page, model)
                                Tab.NEWS -> NewsTab(ui, page, model)
                            }
                        }
                    }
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

@Composable
private fun TabCapsule(selected: Tab, choose: (Tab) -> Unit) {
    val colors = MaterialTheme.colorScheme
    val reduced = LocalReducedMotion.current
    val view = LocalView.current
    Surface(
        modifier = Modifier.navigationBarsPadding()
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
            .padding(horizontal = 12.dp, vertical = 8.dp)
            .fillMaxWidth().wrapContentWidth(Alignment.CenterHorizontally).widthIn(max = 520.dp),
        shape = CircleShape,
        color = colors.surface,
        border = BorderStroke(1.dp, colors.outlineVariant),
        shadowElevation = 6.dp,
    ) {
        SlidingPillTrack(
            selectedIndex = selected.ordinal,
            itemCount = Tab.entries.size,
            pillColor = colors.primaryContainer,
            modifier = Modifier.fillMaxWidth().selectableGroup().padding(6.dp),
        ) { slot ->
            for (tab in Tab.entries) {
                val active = selected == tab
                val ink by animateColorAsState(
                    targetValue = if (active) colors.primary else colors.onSurfaceVariant,
                    animationSpec = tween(fadeDuration(Motion.FastMs, reduced)),
                    label = "tabInk",
                )
                val iconScale by animateFloatAsState(
                    targetValue = if (active && !reduced) 1.06f else 1f,
                    animationSpec = if (reduced) tween(0) else Motion.PillSpring,
                    label = "tabIconScale",
                )
                val interaction = remember { MutableInteractionSource() }
                val spot = when (tab) {
                    Tab.TODAY -> Modifier.tourSpot(TourSpot.TAB_TODAY)
                    Tab.DEADLINES -> Modifier.tourSpot(TourSpot.TAB_DEADLINES)
                    Tab.SUBJECTS -> Modifier.tourSpot(TourSpot.TAB_SUBJECTS)
                    Tab.EXAMS -> Modifier.tourSpot(TourSpot.TAB_EXAMS)
                    Tab.NEWS -> Modifier.tourSpot(TourSpot.TAB_NEWS)
                }
                Column(
                    spot.then(slot(tab.ordinal))
                        .weight(if (tab == Tab.NEWS) 1.12f else 1f)
                        .pressScale(interaction, 0.95f)
                        .clip(CircleShape)
                        .selectable(
                            selected = active,
                            interactionSource = interaction,
                            indication = null,
                            role = Role.Tab,
                        ) {
                            if (!active) performLightHaptic(view)
                            choose(tab)
                        }
                        .heightIn(min = 56.dp).padding(vertical = 6.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
                ) {
                    Icon(
                        tabIcon(tab),
                        null,
                        Modifier.size(22.dp).graphicsLayer {
                            scaleX = iconScale
                            scaleY = iconScale
                        },
                        tint = ink,
                    )
                    Text(tab.label, color = ink, textAlign = TextAlign.Center,
                        style = MaterialTheme.typography.labelSmall, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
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
    FadingColumn(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(d.title, style = MaterialTheme.typography.headlineSmall)
        if (d.course.isNotBlank()) Muted(d.course)
        Group {
            Column(Modifier.padding(Gutter), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(if (d.quiz) "Đóng bài kiểm tra" else "Hạn nộp", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(dueText(d.due), style = MaterialTheme.typography.titleMedium)
                nightNote(d.due)?.let { Muted(it) }
                StatusLabel(d, LocalClassroom.current)
            }
        }
        if (hasDirectLink(d.page)) {
            LButton(if (d.site == CLASSROOM) "Mở trên Classroom" else "Mở trên Courses", { openLink(context, d.page) }, Modifier.fillMaxWidth(), leading = icon("open"))
        }
        if (canSubmit(d.site, d.quiz)) Requirements(d, model.ui.value.sample)
        SubmitEntry(d, model, primary = !hasDirectLink(d.page))
        val description = remember(d) { detailDescription(d) }
        if (description.isNotBlank()) {
            ArticleText(description, d.anchors)
        }
        if (d.links.isNotEmpty()) {
            Text("Tệp và liên kết", style = MaterialTheme.typography.titleMedium)
            GroupOf(d.links) { link ->
                GroupRow(
                    link.name, Uri.parse(link.url).host,
                    onClick = { openLink(context, link.url) },
                    titleColor = MaterialTheme.colorScheme.primary,
                    trailing = {
                        Icon(icon("open"), null, Modifier.padding(end = 8.dp).size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    },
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
    val unreadCount = inbox.items.count { it !in inbox.read }
    FadingList(modifier, contentPadding = PaddingValues(bottom = 32.dp)) {
        if (unreadCount > 0) item(key = "read-all") {
            Row(
                Modifier.fillMaxWidth().padding(start = Gutter, end = 4.dp, top = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Muted("$unreadCount chưa đọc", Modifier.weight(1f), small = true)
                LButton("Đánh dấu đã đọc", { model.noticeAction(NoticeAction.ReadAll) }, kind = Kind.Quiet)
            }
        }
        itemsIndexed(inbox.items, key = { _, notice -> noticeKey(notice) }) { index, n ->
            if (index > 0 || unreadCount > 0) Hairline(Modifier.padding(horizontal = Gutter))
            val unread = n !in inbox.read
            val pinned = n in inbox.pinned
            NoticeRow(n, unread, pinned) { model.readNotice(n) }
        }
    }
}

@Composable
private fun Reader(n: uniffi.lumus_core.NoticeInfo, ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    var confirm by remember { mutableStateOf(false) }
    if (confirm) androidx.compose.material3.AlertDialog(
        onDismissRequest = { confirm = false },
        containerColor = MaterialTheme.colorScheme.surface,
        title = { Text("Xoá khỏi hộp thông báo?") },
        confirmButton = {
            TextButton({ confirm = false; model.noticeAction(NoticeAction.Delete, n) }) {
                Text("Xoá", color = MaterialTheme.colorScheme.error)
            }
        },
        dismissButton = { TextButton({ confirm = false }) { Text("Huỷ") } },
    )
    val pinned = n in ui.inbox.pinned
    val read = n in ui.inbox.read
    FadingList(modifier, contentPadding = pagePadding(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item("meta") { Muted(if (n.schoolDate() != null) n.kind else "${n.kind} · ${dueText(n.at)}", small = true) }
        item("title") { Text(n.body, style = MaterialTheme.typography.titleLarge) }
        if (n.content.isNotBlank() && n.content != n.body) {
            item("content") {
                ArticleText(n.content, n.anchors)
            }
        }
        if (n.content.isNotBlank() && ("diễn đàn" in n.kind || n.kind == "Tin trường")) {
            item("analyze") {
                LButton("Quét thông báo", {
                    val scan = Screen.Assistant(initial = (n.body + "\n" + n.content).take(16000))
                    val posted = n.analysisDate()
                    scan.posted.value = displayDate(posted?.toString().orEmpty())
                    model.go(scan)
                }, Modifier.fillMaxWidth(), kind = Kind.Tint)
            }
        }
        if ((n.link.startsWith("https://") || n.link.startsWith("http://")) && hasDirectLink(n.link)) {
            item("source") {
                LButton(
                    if (n.link.startsWith("https://classroom.google.com/")) "Mở trên Classroom" else "Mở nguồn",
                    { openLink(context, n.link) },
                    Modifier.fillMaxWidth(),
                    kind = Kind.Tint,
                    leading = icon("open"),
                )
            }
        }
        item("actions") {
            Group(Modifier.padding(top = 8.dp)) {
                GroupRow(
                    if (pinned) "Bỏ ghim" else "Ghim thông báo",
                    onClick = { model.noticeAction(if (pinned) NoticeAction.Unpin else NoticeAction.Pin, n) },
                    leading = {
                        Icon(
                            icon("bookmark", filled = pinned), null,
                            tint = if (pinned) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    },
                )
                Hairline(start = Gutter)
                GroupRow(
                    if (read) "Đánh dấu chưa đọc" else "Đánh dấu đã đọc",
                    onClick = { model.noticeAction(if (read) NoticeAction.Unread else NoticeAction.Read, n) },
                    leading = { Icon(icon("done"), null, tint = MaterialTheme.colorScheme.onSurfaceVariant) },
                )
                Hairline(start = Gutter)
                GroupRow(
                    "Xoá thông báo",
                    onClick = { confirm = true },
                    leading = { Icon(icon("trash"), null, tint = MaterialTheme.colorScheme.error) },
                    titleColor = MaterialTheme.colorScheme.error,
                )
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
        SectionHeader("Courses")
        GroupOf(ui.sites, Modifier.tourSpot(TourSpot.COURSES)) { site ->
            val connecting = site.key in ui.connectingSites
            GroupRow(site.name, sub = siteStatusSubtitle(site.signedIn, site.enabled, connecting)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    when {
                        connecting -> LButton("Đang đồng bộ…", {}, kind = Kind.Quiet, enabled = false)
                        site.signedIn -> LButton("Đăng xuất", { model.signOut(site) }, kind = Kind.Quiet)
                        site.enabled -> LButton("Đăng nhập", { model.startLogin(site) }, kind = Kind.Tint)
                    }
                    Switch(
                        checked = site.enabled,
                        onCheckedChange = { model.setSiteEnabled(site, it) },
                        enabled = !connecting,
                        modifier = Modifier.semantics {
                            contentDescription = "Đồng bộ Courses ${site.name}"
                        },
                    )
                }
            }
        }
        GoogleSettings(ui, model, Modifier.tourSpot(TourSpot.GOOGLE))
        if (!ui.sample && ui.studies?.ready == true) ClassroomSettings(ui, model)
        SectionHeader("Portal")
        val ctda = ui.portal?.ctda == true
        val context = LocalContext.current
        Group(Modifier.tourSpot(TourSpot.PORTAL)) {
            if (ctda) {
                GroupRow(
                    "Thời khoá biểu CTĐA",
                    "Thời khoá biểu (PDF), lịch thi chi tiết và kế hoạch năm học lấy từ ctda.hcmus.edu.vn.",
                    onClick = { model.timetableDocument { openFile(context, it, model::notify) } },
                ) {
                    LButton(
                        if (ui.pdfLoading) "Đang tải…" else "TKB (PDF)",
                        { model.timetableDocument { openFile(context, it, model::notify) } },
                        kind = Kind.Tint,
                    )
                }
            }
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

