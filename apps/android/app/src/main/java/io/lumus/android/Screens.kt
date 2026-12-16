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
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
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
fun LumusScreen(model: LumusModel, onClose: () -> Unit) {
    val ui by model.ui.collectAsStateWithLifecycle()
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(ui.message) {
        ui.message?.let {
            snackbar.showSnackbar(it)
            model.dismissMessage()
        }
    }
    BackHandler { if (!model.goBack()) onClose() }

    val screen = ui.screen
    if (screen is Screen.Login) {
        LoginScreen(screen.site, screen.request, onBack = { model.goBack() }) { uri ->
            model.finishLogin(screen.site, screen.request, uri)
        }
        return
    }
    val (title, actions) = when (screen) {
        Screen.Home -> "Lumus" to true
        Screen.Setup -> "Khoa và chương trình" to false
        Screen.Notices -> "Đã thông báo" to false
        Screen.Settings -> "Cài đặt" to false
        is Screen.Detail -> "Chi tiết" to false
        is Screen.Login -> "" to false
    }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(title) },
                navigationIcon = {
                    if (screen != Screen.Home && !(screen == Screen.Setup && ui.studies?.ready != true)) {
                        TextButton(onClick = { model.goBack() }) { Text("Quay lại") }
                    }
                },
                actions = {
                    if (actions) {
                        TextButton(onClick = { model.go(Screen.Notices) }) { Text("Thông báo") }
                        TextButton(onClick = { model.go(Screen.Settings) }) { Text("Cài đặt") }
                    }
                },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        val inner = Modifier.padding(padding).fillMaxSize()
        when (screen) {
            Screen.Setup -> SetupScreen(ui.faculties, ui.studies, inner, model::saveChoice)
            Screen.Home -> HomeScreen(ui, inner, model)
            Screen.Notices -> NoticesScreen(ui, inner, model)
            Screen.Settings -> SettingsScreen(ui, inner, model)
            is Screen.Detail -> DetailScreen(
                ui.agenda?.items?.firstOrNull { it.site == screen.item.site && it.id == screen.item.id } ?: screen.item,
                inner,
            )
            is Screen.Login -> Unit
        }
    }
}

@Composable
private fun Choice(text: String, selected: Boolean, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .selectable(selected, onClick = onClick, role = Role.RadioButton)
            .padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(selected = selected, onClick = null)
        Text(text, Modifier.padding(start = 8.dp))
    }
}

@Composable
private fun Heading(text: String) {
    Text(text, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 16.dp, bottom = 4.dp))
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
    Column(modifier.verticalScroll(rememberScrollState()).padding(16.dp)) {
        Text("Lumus dùng lựa chọn này để biết bạn học trên trang Courses nào.")
        Heading("Khoa")
        for (f in faculties) Choice(f.name, f.key == faculty) {
            faculty = f.key
            major = null
            program = null
        }
        if (chosen != null) {
            Heading("Ngành")
            Choice("Chưa chọn", major == null) { major = null }
            for (m in chosen.majors) Choice(m.name, m.name == major) {
                major = m.name
                if (m.programs.none { it.key == program }) program = null
            }
            Heading("Chương trình")
            Choice("Chưa chọn", program == null) { program = null }
            for (p in programs) Choice(p.name, p.key == program) { program = p.key }
        }
        Spacer(Modifier.height(16.dp))
        Button(onClick = { faculty?.let { onSave(it, major, program) } }, enabled = faculty != null) {
            Text("Lưu")
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    AskForNotifications()
    val now = System.currentTimeMillis() / 1000
    val list = remember(ui.agenda, now / 60) { sections(ui.agenda?.items.orEmpty(), now) }
    PullToRefreshBox(isRefreshing = ui.loading, onRefresh = { model.refresh() }, modifier = modifier) {
        LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val missing = ui.sites.filter { !it.signedIn }
            items(missing, key = { "site-" + it.key }) { site ->
                Card(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(16.dp)) {
                        Text("Courses ${site.name}", fontWeight = FontWeight.SemiBold)
                        Text("Chưa đăng nhập. Đăng nhập để Lumus đọc hạn nộp và nhắc bạn.")
                        Spacer(Modifier.height(8.dp))
                        Button(onClick = { model.startLogin(site) }) { Text("Đăng nhập") }
                    }
                }
            }
            ui.agenda?.let { agenda ->
                item(key = "synced") {
                    Text(
                        "Cập nhật lúc ${dueText(agenda.synced)}" +
                            if (agenda.quizMissing) ". Có trang chưa trả về bài kiểm tra." else "",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            if (list.isEmpty() && missing.size < ui.sites.size && !ui.loading) {
                item(key = "empty") { Text("Không có hạn nộp nào sắp tới.", Modifier.padding(vertical = 24.dp)) }
            }
            for (section in list) {
                item(key = "h-" + section.title) {
                    Text(section.title, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 8.dp))
                }
                items(section.items, key = { it.site + "-" + it.id }) { d ->
                    DeadlineRow(d) { model.go(Screen.Detail(d)) }
                }
            }
        }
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

@Composable
private fun DeadlineRow(d: Deadline, onClick: () -> Unit) {
    Card(Modifier.fillMaxWidth().clickable(onClick = onClick)) {
        Column(Modifier.padding(16.dp)) {
            Text(d.title, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(d.course, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(dueText(d.due), style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                StatusLabel(d)
            }
        }
    }
}

@Composable
private fun StatusLabel(d: Deadline) {
    val color = when (d.status) {
        DeadlineStatus.SUBMITTED -> MaterialTheme.colorScheme.primary
        DeadlineStatus.UNKNOWN -> MaterialTheme.colorScheme.error
        else -> MaterialTheme.colorScheme.onSurfaceVariant
    }
    Text(
        (if (d.quiz) "Bài kiểm tra · " else "") + statusText(d.status),
        style = MaterialTheme.typography.labelMedium,
        color = color,
    )
}

private fun openLink(context: android.content.Context, url: String) {
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    } catch (_: android.content.ActivityNotFoundException) {
    }
}

@Composable
fun DetailScreen(d: Deadline, modifier: Modifier) {
    val context = LocalContext.current
    Column(modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(d.title, style = MaterialTheme.typography.headlineSmall)
        Text(d.course, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text("Hạn: ${dueText(d.due)}")
        StatusLabel(d)
        if (d.page.isNotEmpty()) {
            Button(onClick = { openLink(context, d.page) }) { Text("Mở trên Courses") }
        }
        if (d.description.isNotBlank()) {
            HorizontalDivider()
            Text(d.description)
        }
        for (link in d.links) {
            AssistChip(onClick = { openLink(context, link.url) }, label = { Text(link.name) })
        }
    }
}

@Composable
fun NoticesScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val context = LocalContext.current
    if (ui.notices.isEmpty()) {
        Text("Chưa có thông báo nào.", modifier.padding(16.dp))
        return
    }
    LazyColumn(modifier, contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(ui.notices) { n ->
            val item = ui.agenda?.items?.firstOrNull { it.page == n.link && n.link.isNotEmpty() }
            Card(
                Modifier.fillMaxWidth().clickable(enabled = n.link.isNotEmpty()) {
                    if (item != null) model.go(Screen.Detail(item)) else openLink(context, n.link)
                },
            ) {
                Column(Modifier.padding(16.dp)) {
                    Text(n.kind, fontWeight = FontWeight.SemiBold)
                    Text(n.body)
                    if (n.content.isNotBlank()) {
                        Text(n.content, style = MaterialTheme.typography.bodySmall, maxLines = 4, overflow = TextOverflow.Ellipsis)
                    }
                    Text(dueText(n.at), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

@Composable
fun SettingsScreen(ui: UiState, modifier: Modifier, model: LumusModel) {
    val faculty = ui.faculties.firstOrNull { it.key == ui.studies?.faculty }
    val program = faculty?.majors?.flatMap { it.programs }?.firstOrNull { it.key == ui.studies?.program }
    Column(modifier.verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Heading("Khoa và chương trình")
        Text(listOfNotNull(faculty?.name, ui.studies?.major, program?.name).joinToString(" · ").ifEmpty { "Chưa chọn" })
        OutlinedButton(onClick = { model.go(Screen.Setup) }) { Text("Đổi") }
        Heading("Courses")
        for (site in ui.sites) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(site.name, fontWeight = FontWeight.SemiBold)
                    Text(if (site.signedIn) "Đã đăng nhập" else "Chưa đăng nhập", style = MaterialTheme.typography.bodySmall)
                }
                if (site.signedIn) {
                    OutlinedButton(onClick = { model.signOut(site) }) { Text("Đăng xuất") }
                } else {
                    Button(onClick = { model.startLogin(site) }) { Text("Đăng nhập") }
                }
            }
        }
        Heading("Nhắc hạn")
        Text(
            "Lumus kiểm tra Courses ở chế độ nền khoảng 15 phút một lần khi có mạng. " +
                "Android có thể kiểm tra thưa hơn khi máy đang tiết kiệm pin.",
        )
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
                title = { Text("Đăng nhập Courses ${site.name}") },
                navigationIcon = { TextButton(onClick = onBack) { Text("Huỷ") } },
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
